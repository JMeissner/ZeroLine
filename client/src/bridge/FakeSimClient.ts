import type { Command, ContentDef, MapDef, Setup, Speed, View } from './protocol';
import { Listeners, type SimClient, type SimEvent, type Unsubscribe } from './SimClient';

/** A SimClient for tests: records what it was asked and replies only when told to. */
export class FakeSimClient implements SimClient {
  readonly started: { content: ContentDef; map: MapDef; setup: Setup; seed: bigint }[] = [];
  readonly speeds: Speed[] = [];
  readonly views: View[] = [];
  readonly sent: Command[] = [];
  disposed = false;
  private readonly listeners = new Listeners<SimEvent>();

  start(content: ContentDef, map: MapDef, setup: Setup, seed: bigint): void {
    this.started.push({ content, map, setup, seed });
  }

  setSpeed(speed: Speed): void {
    this.speeds.push(speed);
  }

  setView(view: View): void {
    this.views.push(view);
  }

  send(commands: Command[]): void {
    this.sent.push(...commands);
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
