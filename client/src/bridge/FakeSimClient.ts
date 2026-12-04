import type { Command, ContentDef, MapDef, MissionSetup, ClockSpeed, View } from './protocol';
import { Listeners, type SimClient, type SimEvent, type Unsubscribe } from './SimClient';

/** A SimClient for tests: records what it was asked and replies only when told to. */
export class FakeSimClient implements SimClient {
  readonly started: { content: ContentDef; map: MapDef; mission: MissionSetup; seed: bigint }[] = [];
  readonly speeds: ClockSpeed[] = [];
  /** Every `setPaused`, in order. */
  readonly pauses: boolean[] = [];
  readonly views: View[] = [];
  readonly sent: Command[] = [];
  readonly restarts: MissionSetup[] = [];
  /** Each restart's seed, in the same order. */
  readonly restartSeeds: bigint[] = [];
  disposed = false;
  private readonly listeners = new Listeners<SimEvent>();

  start(content: ContentDef, map: MapDef, mission: MissionSetup, seed: bigint): void {
    this.started.push({ content, map, mission, seed });
  }

  setSpeed(speed: ClockSpeed): void {
    this.speeds.push(speed);
  }

  setPaused(paused: boolean): void {
    this.pauses.push(paused);
  }

  setView(view: View): void {
    this.views.push(view);
  }

  send(commands: Command[]): void {
    this.sent.push(...commands);
  }

  restart(mission: MissionSetup, seed: bigint): void {
    this.restarts.push(mission);
    this.restartSeeds.push(seed);
  }

  onMessage(listener: (event: SimEvent) => void): Unsubscribe {
    return this.listeners.add(listener);
  }

  dispose(): void {
    this.disposed = true;
    this.listeners.clear();
  }

  /** Test helper: deliver an event as if the worker had sent it. */
  emit(event: SimEvent): void {
    this.listeners.emit(event);
  }
}
