import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import type { Snapshot } from '../bridge/snapshot';
import type { SimView } from '../state/store';

/** Where snapshots go to be drawn (the renderer, or a fake in tests). */
export type SnapshotSink = { setSnapshot(snapshot: Snapshot, tickMs: number): void };

/** Feeds simulation events into the battlefield and the view-model store. */
export function connectSim(client: SimClient, setSim: (sim: SimView) => void, battlefield: SnapshotSink): Unsubscribe {
  return client.onMessage((event: SimEvent) => {
    switch (event.kind) {
      case 'ready':
        setSim({
          kind: 'running',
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
