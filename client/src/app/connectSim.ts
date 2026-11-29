import type { MapDef } from '../bridge/protocol';
import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import type { Snapshot } from '../bridge/snapshot';
import type { SimView } from '../state/store';

/** Where the map and snapshots go to be drawn (the renderer, or a fake in tests). */
export type Battlefield = {
  showMap(map: MapDef): void;
  setSnapshot(snapshot: Snapshot, tickMs: number): void;
};

/**
 * Feeds simulation events into the battlefield and the view-model store. The map is drawn
 * on `ready`, once the sim has accepted it, so a rejected map is never drawn.
 */
export function connectSim(
  client: SimClient,
  map: MapDef,
  setSim: (sim: SimView) => void,
  battlefield: Battlefield,
): Unsubscribe {
  const mapName = map.name;
  return client.onMessage((event: SimEvent) => {
    switch (event.kind) {
      case 'ready':
        battlefield.showMap(map);
        setSim({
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
        setSim({
          kind: 'running',
          mapName,
          tick: event.snapshot.tick,
          agentCount: event.snapshot.agentCount,
          speed: event.speed,
          stepMs: event.stepMs,
        });
        break;
      case 'error':
        setSim({ kind: 'failed', message: event.message });
        break;
    }
  });
}
