import type { Catalog, Clock, Command, ContentDef, MapDef, MissionSetup, SimStatus, ClockSpeed, TickEvents, View } from './protocol';
import type { Snapshot } from './snapshot';

export type Unsubscribe = () => void;

/** What the simulation reports, with snapshots already decoded. */
export type SimEvent =
  | { kind: 'ready'; status: SimStatus; clock: Clock; catalog: Catalog }
  | {
      kind: 'snapshot';
      snapshot: Snapshot;
      clock: Clock;
      tickMs: number;
      stepMs: number;
      /** Living agents of both sides. */
      agents: number;
      events: TickEvents[];
    }
  | { kind: 'clock'; clock: Clock }
  | { kind: 'error'; message: string };

/** The client's only way to talk to the simulation. */
export interface SimClient {
  start(content: ContentDef, map: MapDef, mission: MissionSetup, seed: bigint): void;
  setSpeed(speed: ClockSpeed): void;
  /** Stops the worker's clock (the pause menu), or starts it again. */
  setPaused(paused: boolean): void;
  /** Which side's picture the next snapshots show. */
  setView(view: View): void;
  /** Queues commands for the next tick. */
  send(commands: Command[]): void;
  /** Ends the running battle and starts `mission` on the same content and map with
   * `seed`; `ready` and a snapshot follow, as after `start`. */
  restart(mission: MissionSetup, seed: bigint): void;
  onMessage(listener: (event: SimEvent) => void): Unsubscribe;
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
