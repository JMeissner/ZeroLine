import type { FromWorker } from './protocol';
import { Listeners, type SimClient, type Unsubscribe } from './SimClient';

/** A SimClient for tests: records what it was asked and replies only when told to. */
export class FakeSimClient implements SimClient {
  readonly started: bigint[] = [];
  disposed = false;
  private readonly listeners = new Listeners<FromWorker>();

  start(seed: bigint): void {
    this.started.push(seed);
  }

  onMessage(listener: (message: FromWorker) => void): Unsubscribe {
    return this.listeners.add(listener);
  }

  dispose(): void {
    this.disposed = true;
    this.listeners.clear();
  }

  /** Test helper: deliver a message as if the worker had sent it. */
  send(message: FromWorker): void {
    this.listeners.emit(message);
  }
}
