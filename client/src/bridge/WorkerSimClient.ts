import type { FromWorker, ToWorker } from './protocol';
import { Listeners, type SimClient, type Unsubscribe } from './SimClient';

/** Runs the simulation in a Web Worker. */
export class WorkerSimClient implements SimClient {
  private readonly worker = new Worker(new URL('../worker/sim.worker.ts', import.meta.url), { type: 'module' });
  private readonly listeners = new Listeners<FromWorker>();

  constructor() {
    this.worker.onmessage = (event: MessageEvent<FromWorker>) => this.listeners.emit(event.data);
    this.worker.onerror = (event) => this.listeners.emit({ kind: 'error', message: event.message || 'worker failed' });
  }

  start(seed: bigint): void {
    const message: ToWorker = { kind: 'init', seed };
    this.worker.postMessage(message);
  }

  onMessage(listener: (message: FromWorker) => void): Unsubscribe {
    return this.listeners.add(listener);
  }

  dispose(): void {
    this.listeners.clear();
    this.worker.terminate();
  }
}
