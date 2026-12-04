import type { Command, ContentDef, FromWorker, MapDef, MissionSetup, SnapshotLayout, ClockSpeed, ToWorker, View } from './protocol';
import { Listeners, type SimClient, type SimEvent, type Unsubscribe } from './SimClient';
import { decodeSnapshot } from './snapshot';

/** Runs the simulation in a Web Worker. */
export class WorkerSimClient implements SimClient {
  private readonly worker = new Worker(new URL('../worker/sim.worker.ts', import.meta.url), { type: 'module' });
  private readonly listeners = new Listeners<SimEvent>();
  private layout: SnapshotLayout | undefined;

  constructor() {
    this.worker.onmessage = (event: MessageEvent<FromWorker>) => this.receive(event.data);
    this.worker.onerror = (event) => this.listeners.emit({ kind: 'error', message: event.message || 'worker failed' });
  }

  start(content: ContentDef, map: MapDef, mission: MissionSetup, seed: bigint): void {
    this.post({ kind: 'init', content, map, mission, seed });
  }

  setSpeed(speed: ClockSpeed): void {
    this.post({ kind: 'setSpeed', speed });
  }

  setPaused(paused: boolean): void {
    this.post({ kind: 'setPaused', paused });
  }

  setView(view: View): void {
    this.post({ kind: 'setView', view });
  }

  send(commands: Command[]): void {
    if (commands.length > 0) this.post({ kind: 'commands', commands });
  }

  restart(mission: MissionSetup, seed: bigint): void {
    this.post({ kind: 'restart', mission, seed });
  }

  onMessage(listener: (event: SimEvent) => void): Unsubscribe {
    return this.listeners.add(listener);
  }

  dispose(): void {
    this.listeners.clear();
    this.worker.terminate();
  }

  private post(message: ToWorker): void {
    this.worker.postMessage(message);
  }

  private receive(message: FromWorker): void {
    switch (message.kind) {
      case 'ready':
        this.layout = message.layout;
        this.listeners.emit({ kind: 'ready', status: message.status, clock: message.clock, catalog: message.catalog });
        break;
      case 'snapshot': {
        if (!this.layout) {
          this.listeners.emit({ kind: 'error', message: 'snapshot arrived before ready' });
          return;
        }
        try {
          const snapshot = decodeSnapshot(message.buffer, this.layout);
          const { clock, tickMs, stepMs, agents, events } = message;
          this.listeners.emit({ kind: 'snapshot', snapshot, clock, tickMs, stepMs, agents, events });
        } catch (error) {
          this.listeners.emit({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
        }
        break;
      }
      case 'clock':
      case 'error':
        this.listeners.emit(message);
        break;
    }
  }
}
