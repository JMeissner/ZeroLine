import type { Catalog, MapDef, PresentationEvent } from '../bridge/protocol';
import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import type { Snapshot, SquadView } from '../bridge/snapshot';
import { NO_SQUADS, type SquadCounts, type ViewModel } from '../state/store';

/** How many events the panel lists. */
export const EVENT_LOG_LENGTH = 5;

/** Where the map and snapshots go to be drawn (the renderer, or a fake in tests). */
export type Battlefield = {
  showMap(map: MapDef, catalog: Catalog): void;
  setSnapshot(snapshot: Snapshot, tickMs: number): void;
};

/** The store setters this wiring uses. */
export type SimSink = Pick<ViewModel, 'setSim' | 'setSquads' | 'setEvents'>;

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
      case 'snapshot':
        battlefield.setSnapshot(event.snapshot, event.tickMs);
        view.setSim({
          kind: 'running',
          mapName,
          tick: event.snapshot.tick,
          agentCount: event.snapshot.agentCount,
          speed: event.speed,
          stepMs: event.stepMs,
        });
        view.setSquads(countSquads(event.snapshot.squads));
        if (event.events.length > 0) {
          log = [...log, ...event.events.map((e) => eventText(e, map))].slice(-EVENT_LOG_LENGTH);
          view.setEvents(log);
        }
        if (catalog) onSnapshot?.(event.snapshot, catalog);
        break;
      case 'error':
        view.setSim({ kind: 'failed', message: event.message });
        break;
    }
  });
}

export function countSquads(squads: readonly SquadView[]): SquadCounts {
  const counts = { ...NO_SQUADS, total: squads.length };
  for (const squad of squads) counts[squad.status] += 1;
  return counts;
}

/** One line for the panel's event log. */
export function eventText(event: PresentationEvent, map: MapDef): string {
  switch (event.kind) {
    case 'demolished':
      return `${map.destructibles[event.target]?.name ?? `Destructible ${event.target}`} destroyed`;
    case 'commandRejected':
      return `Rejected: ${event.reason}`;
  }
}
