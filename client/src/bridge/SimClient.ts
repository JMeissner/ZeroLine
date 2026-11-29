import type { FromWorker } from './protocol';

export type Unsubscribe = () => void;

/** The client's only way to talk to the simulation. */
export interface SimClient {
  start(seed: bigint): void;
  onMessage(listener: (message: FromWorker) => void): Unsubscribe;
  dispose(): void;
}

/** Shared listener bookkeeping for SimClient implementations. */
export class Listeners<T> {
  private readonly listeners = new Set<(value: T) => void>();

  add(listener: (value: T) => void): Unsubscribe {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  emit(value: T): void {
    for (const listener of this.listeners) listener(value);
  }

  clear(): void {
    this.listeners.clear();
  }
}
