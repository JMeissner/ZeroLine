import type { MapDef, Setup, Speed } from './protocol';
import { Listeners, type SimClient, type SimEvent, type Unsubscribe } from './SimClient';

/** A SimClient for tests: records what it was asked and replies only when told to. */
export class FakeSimClient implements SimClient {
  readonly started: { map: MapDef; setup: Setup; seed: bigint }[] = [];
  readonly speeds: Speed[] = [];
  disposed = false;
  private readonly listeners = new Listeners<SimEvent>();

  start(map: MapDef, setup: Setup, seed: bigint): void {
    this.started.push({ map, setup, seed });
  }

  setSpeed(speed: Speed): void {
    this.speeds.push(speed);
  }

  onMessage(listener: (event: SimEvent) => void): Unsubscribe {
    return this.listeners.add(listener);
  }

  dispose(): void {
    this.disposed = true;
    this.listeners.clear();
  }

  /** Test helper: deliver an event as if the worker had sent it. */
  send(event: SimEvent): void {
    this.listeners.emit(event);
  }
}
