import { decodeSectors } from '../bridge/mapGrid';
import type { Catalog, Defense, MapDef, MissionResult, PresentationEvent, SquadRef, TickEvents } from '../bridge/protocol';
import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import { type IntelView, Side, type Snapshot, type SquadView, sideOf, type Viewer } from '../bridge/snapshot';
import { briefingView } from './briefingText';
import { debriefView } from './debriefText';
import { intelText } from './intelText';
import { ObjectiveTracker } from './objectiveTracker';
import { strikeText } from './strikeText';
import { newsText } from './territoryText';
import {
  type AbilityItem,
  type BattleView,
  type CommandInfo,
  type MissionView,
  NO_BATTLE,
  NO_COMMAND_POINTS,
  NO_SQUADS,
  type PaletteItem,
  type PerSide,
  RADIO_LENGTH,
  type RadioReport,
  type SquadCounts,
  type ViewModel,
} from '../state/store';

/** How many events the panel lists. */
export const EVENT_LOG_LENGTH = 8;
/** How long a refused order's reason, or news of the front, stays up, ms. */
export const NOTICE_MS = 4000;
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
export type SimSink = Pick<
  ViewModel,
  | 'setSim'
  | 'setSquads'
  | 'setBattle'
  | 'setEvents'
  | 'setMission'
  | 'setNotice'
  | 'setNews'
  | 'setIntel'
  | 'setRadio'
  | 'setCommand'
  | 'setAbilities'
  | 'setBriefing'
  | 'setObjective'
  | 'setDebrief'
>;

/** What the flow hears from the battle (`app/flow.ts`). */
export type BattleHooks = {
  /** The defense standing when the assault started. */
  onDefense?: (defense: Defense) => void;
  /** The battle was decided (once, after the debrief view is in the store). */
  onResolved?: (result: MissionResult) => void;
};

/** Called with every snapshot, once the catalog is known (the tools use it). */
export type SnapshotListener = (snapshot: Snapshot, catalog: Catalog) => void;

/**
 * Feeds simulation events into the battlefield and the view-model store. The map is drawn
 * on `ready`, once the sim has accepted it, so a rejected map is never drawn. The phase and
 * the budget come from the snapshots (the sim is the only source of truth); a refused
 * order's reason is shown for `NOTICE_MS`, and so is news of the front (a sector changing
 * hands, a wave arriving). The enemy commander's reports go to the radio line (the last
 * `RADIO_LENGTH`, newest first), and so do the enemy's strikes (`Enemy artillery on Old
 * town`); its plan goes to the intel; a command of its the sim rejected is a bug in its
 * doctrine, logged in dev. The viewer's command points and abilities come from the
 * snapshots, named from the catalog.
 */
export function connectSim(
  client: SimClient,
  map: MapDef,
  view: SimSink,
  battlefield: Battlefield,
  onSnapshot?: SnapshotListener,
  hooks: BattleHooks = {},
): Unsubscribe {
  const mapName = map.name;
  let catalog: Catalog | undefined;
  let log: string[] = [];
  let tally = new BattleTally();
  /** The unit of every squad seen so far, by ref, to name the destroyed ones. */
  let units = new Map<string, number>();
  let mission = new MissionTracker();
  let objective: ObjectiveTracker | undefined;
  let notices = 0;
  const notice = (reason: string) => {
    const mine = ++notices;
    view.setNotice(reason);
    setTimeout(() => {
      if (notices === mine) view.setNotice(undefined);
    }, NOTICE_MS);
  };
  let newsCount = 0;
  const news = (text: string) => {
    const mine = ++newsCount;
    view.setNews(text);
    setTimeout(() => {
      if (newsCount === mine) view.setNews(undefined);
    }, NOTICE_MS);
  };
  /** Each sector's holder in the first snapshot: the mission's starting ground. */
  let starting: Side[] | undefined;
  let radio: RadioReport[] = [];
  let reports = 0;
  let intel: IntelView | undefined;
  const sectors = decodeSectors(map);
  let command: CommandInfo | undefined;
  let abilities: AbilityItem[] = [];
  /** A new battle (the first, or a restart): nothing of the last one stays. */
  const fresh = (next: Catalog) => {
    log = [];
    tally = new BattleTally();
    units = new Map();
    mission = new MissionTracker();
    starting = undefined;
    radio = [];
    intel = undefined;
    command = undefined;
    abilities = [];
    objective = next.mission.objective && new ObjectiveTracker(next, map);
    view.setEvents([]);
    view.setBattle(NO_BATTLE);
    view.setSquads(NO_SQUADS);
    view.setRadio([]);
    view.setNews(undefined);
    view.setNotice(undefined);
    view.setCommand(NO_COMMAND_POINTS);
    view.setAbilities([]);
    view.setObjective(undefined);
    view.setBriefing(briefingView(next, map));
  };
  return client.onMessage((event: SimEvent) => {
    switch (event.kind) {
      case 'ready':
        catalog = event.catalog;
        fresh(event.catalog);
        mission.setCatalog(event.catalog);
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
        const next = mission.add(snapshot, event.events);
        if (next) view.setMission(next);
        const refused = event.events.flatMap((t) => t.events).filter((e) => e.kind === 'commandRejected')
          .at(-1);
        if (refused?.kind === 'commandRejected') notice(refused.reason);
        const name = (squad: SquadRef) => {
          const unit = units.get(refKey(squad));
          return (unit !== undefined && catalog?.units[unit]?.name) || 'Squad';
        };
        for (const squad of snapshot.squads) units.set(refKey(squad.ref), squad.unit);
        starting ??= snapshot.sectors.map((s) => s.holder);
        const ground = starting;
        const told = event.events
          .flatMap((t) => t.events)
          .flatMap((e) => newsText(e, map, snapshot.viewer, ground) ?? []);
        const latest = told.at(-1);
        if (latest) news(latest);
        const lines = event.events
          .flatMap((t) => t.events)
          .flatMap((e) => eventText(e, map, name, snapshot.viewer) ?? newsText(e, map, snapshot.viewer, ground) ?? []);
        if (lines.length > 0) {
          log = [...log, ...lines].slice(-EVENT_LOG_LENGTH);
          view.setEvents(log);
        }
        if (!sameIntel(intel, snapshot.intel)) {
          intel = snapshot.intel;
          view.setIntel(snapshot.intel);
        }
        if (catalog) {
          const next = commandInfo(snapshot);
          if (!sameJson(command, next)) {
            command = next;
            view.setCommand(next);
          }
          const items = abilityItems(snapshot, catalog);
          if (!sameJson(abilities, items)) {
            abilities = items;
            view.setAbilities(items);
          }
        }
        const player = catalog?.mission.player ?? 'defender';
        const heard: RadioReport[] = [];
        for (const { tick, events } of event.events) {
          for (const e of events) {
            if (e.kind === 'strikeCalled' && e.side !== player && catalog) {
              const text = strikeText(e.ability, e.at, catalog, map, sectors);
              heard.push({ id: ++reports, at: mission.secondsAt(tick), text });
            } else if (e.kind === 'intel') {
              heard.push({ id: ++reports, at: mission.secondsAt(tick), text: intelText(e.report, map) });
            } else if (e.kind === 'wired' && e.side === player) {
              const bridge = map.destructibles[e.bridge]?.name ?? `Bridge ${e.bridge}`;
              heard.push({ id: ++reports, at: mission.secondsAt(tick), text: `${bridge} wired` });
            } else if (e.kind === 'commanderRejected' && import.meta.env.DEV) {
              console.warn(`The enemy commander's command was rejected: ${e.reason}`, e.command);
            }
          }
        }
        if (heard.length > 0) {
          radio = [...heard.reverse(), ...radio].slice(0, RADIO_LENGTH);
          view.setRadio(radio);
        }
        const panel = objective?.add(snapshot);
        if (panel) view.setObjective(panel);
        if (catalog) onSnapshot?.(snapshot, catalog);
        for (const e of event.events.flatMap((t) => t.events)) {
          if (e.kind === 'defense') hooks.onDefense?.(e.defense);
          if (e.kind === 'missionResolved') {
            view.setDebrief(debriefView(e.result, map));
            hooks.onResolved?.(e.result);
          }
        }
        break;
      }
      case 'error':
        view.setSim({ kind: 'failed', message: event.message });
        break;
    }
  });
}

/** The mission as the HUD shows it: the palette from the catalog, the phase and budget
 * from the snapshots, and the assault's clock from the tick it started at. */
export class MissionTracker {
  private units: PaletteItem[] = [];
  private structures: PaletteItem[] = [];
  private total = 0;
  /** The tick the assault started at, once known. */
  private since: number | undefined;
  private shown: MissionView | undefined;

  setCatalog(catalog: Catalog): void {
    this.total = catalog.mission.budget;
    this.units = catalog.mission.units.map((i) => ({ index: i, name: catalog.units[i]?.name ?? `unit ${i}`, cost: catalog.units[i]?.cost ?? 0 }));
    this.structures = catalog.mission.structures.map((i) => ({
      index: i,
      name: catalog.structures[i]?.name ?? `structure ${i}`,
      cost: catalog.structures[i]?.cost ?? 0,
    }));
  }

  /** Game seconds of the assault at `tick` (0 before it started). */
  secondsAt(tick: number): number {
    return this.since === undefined ? 0 : Math.max(0, Math.floor((tick - this.since) / TICKS_PER_SECOND));
  }

  /** The new view, or undefined if nothing the HUD shows changed. */
  add(snapshot: Snapshot, events: readonly TickEvents[]): MissionView | undefined {
    for (const { tick, events: list } of events) {
      if (list.some((e) => e.kind === 'assaultStarted')) this.since = tick;
    }
    // A battle that starts in the assault has run since tick 0.
    if (snapshot.phase === 'assault' && this.since === undefined) this.since = 0;
    const seconds = this.since === undefined ? 0 : Math.floor((snapshot.tick - this.since) / TICKS_PER_SECOND);
    const shown = this.shown;
    const zones = snapshot.zones.length;
    const { arrived, total, nextInTicks } = snapshot.waves;
    const nextSeconds = nextInTicks === undefined ? undefined : Math.ceil(nextInTicks / TICKS_PER_SECOND);
    const same =
      shown?.phase === snapshot.phase &&
      shown.budget === snapshot.budget &&
      shown.assaultSeconds === seconds &&
      shown.zones === zones &&
      shown.momentum === snapshot.momentum &&
      shown.waves.arrived === arrived &&
      shown.waves.total === total &&
      shown.waves.nextSeconds === nextSeconds;
    if (same) return undefined;
    this.shown = {
      phase: snapshot.phase,
      budget: snapshot.budget,
      total: this.total,
      units: this.units,
      structures: this.structures,
      assaultSeconds: seconds,
      zones,
      momentum: snapshot.momentum,
      waves: { arrived, total, nextSeconds },
    };
    return this.shown;
  }
}

/** The viewer's command points, as the ability bar shows them. */
export function commandInfo(snapshot: Snapshot): CommandInfo {
  const { points, max, progress } = snapshot.command;
  // Hundredths: the bar changes only when they do.
  return { points, max, progress: Math.round(progress * 100) / 100 };
}

/** The viewer's abilities, named from the catalog, ready in whole game seconds. */
export function abilityItems(snapshot: Snapshot, catalog: Catalog): AbilityItem[] {
  return snapshot.abilities.map((a) => {
    const def = catalog.abilities[a.def];
    return {
      index: a.def,
      name: def?.name ?? `ability ${a.def}`,
      cost: def?.cost ?? 0,
      readySeconds: Math.ceil(a.readyInTicks / TICKS_PER_SECOND),
    };
  });
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Whether two intel views say the same. */
function sameIntel(a: IntelView | undefined, b: IntelView): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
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
    case 'assaultStarted':
      return 'The assault has started';
    case 'squadWithdrawn':
    case 'shot':
    case 'killed':
    case 'explosion':
    case 'sectorTaken': // told as news of the front (`newsText`)
    case 'waveArrived':
    case 'intel': // on the radio line
    case 'strikeCalled': // the enemy's on the radio line; all of them on the map
    case 'commanderRejected': // a bug in the doctrine, logged in dev
    case 'wired': // on the radio line
    case 'defense':
    case 'missionResolved': // the debrief
      return undefined;
  }
}
