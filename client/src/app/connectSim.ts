import type { FromWorker } from '../bridge/protocol';
import type { SimClient, Unsubscribe } from '../bridge/SimClient';
import type { SimView } from '../state/store';

/** Feeds simulation messages into the view-model store. */
export function connectSim(client: SimClient, setSim: (sim: SimView) => void): Unsubscribe {
  return client.onMessage((message: FromWorker) => {
    switch (message.kind) {
      case 'ready':
        setSim({ kind: 'ready', status: message.status });
        break;
      case 'error':
        setSim({ kind: 'failed', message: message.message });
        break;
    }
  });
}
