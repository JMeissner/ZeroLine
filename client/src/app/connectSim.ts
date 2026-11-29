import type { Catalog, MapDef, PresentationEvent, SquadRef, TickEvents } from '../bridge/protocol';
import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import { Side, type Snapshot, type SquadView, sideOf, type Viewer } from '../bridge/snapshot';
import { type BattleView, NO_SQUADS, type PerSide, type SquadCounts, type ViewModel } from '../state/store';

/** How many events the panel lists. */
export const EVENT_LOG_LENGTH = 8;
/** The simulation's fixed rate (architecture §2.2): a game second, for the shot rate. */
const TICKS_PER_SECOND = 20;

/** Where the map, snapshots and events go to be drawn (the renderer, or a fake in tests). */
export type Battlefield = {
  showMap(map: MapDef, catalog: Catalog): void;
  setSnapshot(snapshot: Snapshot, tickMs: number): void;
  /** The events of the steps behind a snapshot at `tick` (tracers, blasts, deaths). */
  addEvents(events: readonly TickEvents[], tick: number, tickMs: number): void;
};

/** The store setters this wiring uses. */
export type SimSink = Pick<ViewModel, 'setSim' | 'setSquads' | 'setBattle' | 'setEvents'>;

/** Called with every snapshot, once the catalog is known (the tools use it). */
export type SnapshotListener = (snapshot: Snapshot, catalog: Catalog) => void;

/**
 * Feeds simulation events into the battlefield and the view-model store. The map is drawn
 * on `ready`, once the sim has accepted it, so a rejected map is never drawn.
 */
export function connectSim(
  client: SimClient,
  map: MapDef,
  view: SimSink,
  battlefield: Battlefield,
  onSnapshot?: SnapshotListener,
): Unsubscribe {
  const mapName = map.name;
  let catalog: Catalog | undefined;
  let log: string[] = [];
  const tally = new BattleTally();
  /** The unit of every squad seen so far, by ref, to name the destroyed ones. */
  const units = new Map<string, number>();
  return client.onMessage((event: SimEvent) => {
    switch (event.kind) {
      case 'ready':
        catalog = event.catalog;
        battlefield.showMap(map, event.catalog);
        view.setSim({
          kind: 'running',
          mapName,
          tick: event.status.tick,
          agentCount: event.status.agentCount,
          speed: event.speed,
          stepMs: 0,
        });
        break;
      case 'snapshot': {
        const { snapshot } = event;
        battlefield.setSnapshot(snapshot, event.tickMs);
        battlefield.addEvents(event.events, snapshot.tick, event.tickMs);
        view.setSim({
          kind: 'running',
          mapName,
          tick: snapshot.tick,
          agentCount: event.agents,
          speed: event.speed,
          stepMs: event.stepMs,
        });
        view.setSquads(countSquads(snapshot.squads));
        view.setBattle(tally.add(snapshot, event.events));
        const name = (squad: SquadRef) => {
          const unit = units.get(refKey(squad));
          return (unit !== undefined && catalog?.units[unit]?.name) || 'Squad';
        };
        for (const squad of snapshot.squads) units.set(refKey(squad.ref), squad.unit);
        const lines = event.events
          .flatMap((t) => t.events)
          .flatMap((e) => eventText(e, map, name, snapshot.viewer) ?? []);
        if (lines.length > 0) {
          log = [...log, ...lines].slice(-EVENT_LOG_LENGTH);
          view.setEvents(log);
        }
        if (catalog) onSnapshot?.(snapshot, catalog);
        break;
      }
      case 'error':
        view.setSim({ kind: 'failed', message: event.message });
        break;
    }
  });
}

function refKey(ref: SquadRef): string {
  return `${ref.index}:${ref.version}`;
}

export function countSquads(squads: readonly SquadView[]): SquadCounts {
  const counts = { ...NO_SQUADS, total: squads.length };
  for (const squad of squads) counts[squad.status] += 1;
  return counts;
}

/** Kills so far, and shots over the last game second, from the events; agents per side
 * from the snapshot. */
export class BattleTally {
  private killed: [number, number] = [0, 0];
  /** Shots per tick, for the last game second. */
  private shots: { tick: number; count: number }[] = [];

  add(snapshot: Snapshot, events: readonly TickEvents[]): BattleView {
    for (const { tick, events: list } of events) {
      let count = 0;
      for (const e of list) {
        if (e.kind === 'shot') count += 1;
        else if (e.kind === 'killed') this.killed[sideIndex(e.side)] += 1;
      }
      if (count > 0) this.shots.push({ tick, count });
    }
    this.shots = this.shots.filter((s) => s.tick > snapshot.tick - 1 - TICKS_PER_SECOND);
    return {
      seen: seenPerSide(snapshot),
      killed: [this.killed[0], this.killed[1]],
      shotsPerSecond: this.shots.reduce((sum, s) => sum + s.count, 0),
    };
  }
}

function sideIndex(side: 'defender' | 'attacker'): 0 | 1 {
  return side === 'defender' ? 0 : 1;
}

function seenPerSide(snapshot: Snapshot): PerSide {
  const seen: [number, number] = [0, 0];
  const { words, fields } = snapshot;
  for (let i = 0; i < snapshot.agentCount; i++) {
    seen[sideOf(words[i * fields.stride + fields.style] ?? 0) === Side.Attacker ? 1 : 0] += 1;
  }
  return seen;
}

/** One line for the panel's event log, or none for the frequent combat events. Squads
 * breaking, rallying and taking buildings are logged for the viewer's own side only (the
 * enemy's routing shows on the map). */
export function eventText(
  event: PresentationEvent,
  map: MapDef,
  squadName: (squad: SquadRef) => string,
  viewer: Viewer = 'all',
): string | undefined {
  const own = (side: 'defender' | 'attacker') => viewer === 'all' || viewer === sideIndex(side);
  switch (event.kind) {
    case 'squadBroke':
      return own(event.side) ? `${squadName(event.squad)} broke` : undefined;
    case 'squadRallied':
      return own(event.side) ? `${squadName(event.squad)} rallied` : undefined;
    case 'garrisoned': {
      const building = map.destructibles[event.building]?.name ?? `building ${event.building}`;
      return own(event.side) ? `${squadName(event.squad)} took the ${building}` : undefined;
    }
    case 'demolished':
      return `${map.destructibles[event.target]?.name ?? `Destructible ${event.target}`} destroyed`;
    case 'commandRejected':
      return `Rejected: ${event.reason}`;
    case 'squadDestroyed':
      return `${squadName(event.squad)} destroyed`;
    case 'shot':
    case 'killed':
    case 'explosion':
      return undefined;
  }
}
