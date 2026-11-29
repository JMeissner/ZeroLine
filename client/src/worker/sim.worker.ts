// Sim host: loads sim.wasm, runs the fixed-rate tick loop at the chosen speed, and posts
// one snapshot per wake-up. The sim never learns the speed; it always steps 50 ms.
import init, { SimHandle, snapshotLayout, ticksPerSecond } from '../generated/sim-wasm/sim_wasm';
import type { FromWorker, MapDef, Setup, Speed, ToWorker } from '../bridge/protocol';
import { TickSchedule } from './tickSchedule';

/** Weight of the newest sample in the step-time average. */
const STEP_MS_SMOOTHING = 0.1;

type Host =
  | { kind: 'idle'; speed: Speed }
  | { kind: 'running'; sim: SimHandle; schedule: TickSchedule; timer: ReturnType<typeof setTimeout>; stepMs: number }
  | { kind: 'failed' };

let host: Host = { kind: 'idle', speed: 1 };

function post(message: FromWorker, transfer: Transferable[] = []): void {
  self.postMessage(message, { transfer });
}

function fail(error: unknown): void {
  if (host.kind === 'running') {
    clearTimeout(host.timer);
    host.sim.free();
  }
  host = { kind: 'failed' };
  post({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
}

async function start(map: MapDef, setup: Setup, seed: bigint, speed: Speed): Promise<void> {
  await init();
  // Throws with the sim's problems, one per line, if it rejects the map or the setup.
  const sim = new SimHandle(map, setup, seed);
  const schedule = new TickSchedule(performance.now(), ticksPerSecond(), speed);
  host = { kind: 'running', sim, schedule, timer: setTimeout(wake, schedule.tickMs), stepMs: 0 };
  post({ kind: 'ready', status: sim.status(), layout: snapshotLayout(), speed });
  postSnapshot(host);
}

function wake(): void {
  if (host.kind !== 'running') return;
  try {
    const ticks = host.schedule.take(performance.now());
    for (let i = 0; i < ticks; i++) {
      const before = performance.now();
      host.sim.step();
      const ms = performance.now() - before;
      host.stepMs += (ms - host.stepMs) * STEP_MS_SMOOTHING;
    }
    if (ticks > 0) postSnapshot(host);
    host.timer = setTimeout(wake, host.schedule.msUntilNext(performance.now()));
  } catch (error) {
    fail(error);
  }
}

function postSnapshot(running: Extract<Host, { kind: 'running' }>): void {
  const bytes = running.sim.snapshot();
  const { speed, tickMs } = running.schedule;
  post({ kind: 'snapshot', buffer: bytes.buffer as ArrayBuffer, speed, tickMs, stepMs: running.stepMs }, [bytes.buffer]);
}

function setSpeed(speed: Speed): void {
  switch (host.kind) {
    case 'idle':
      host = { kind: 'idle', speed };
      break;
    case 'running':
      host.schedule.setSpeed(speed, performance.now());
      clearTimeout(host.timer);
      // The next snapshot (at most one tick away) reports the new speed.
      host.timer = setTimeout(wake, host.schedule.msUntilNext(performance.now()));
      break;
    case 'failed':
      break;
  }
}

self.onmessage = (event: MessageEvent<ToWorker>) => {
  const message = event.data;
  switch (message.kind) {
    case 'init':
      if (host.kind !== 'idle') return;
      start(message.map, message.setup, message.seed, host.speed).catch(fail);
      break;
    case 'setSpeed':
      setSpeed(message.speed);
      break;
  }
};
