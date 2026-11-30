// Sim host: loads sim.wasm, runs the fixed-rate tick loop at the chosen speed, and posts
// one snapshot per wake-up, for the chosen view. The sim never learns the speed; it always
// steps 50 ms. Commands that arrive between wake-ups go into the first step of the next
// one; each step's events go out stamped with its tick, filtered for the chosen view.
import init, { SimHandle, snapshotLayout, ticksPerSecond } from '../generated/sim-wasm/sim_wasm';
import {
  type Command,
  type ContentDef,
  DEFAULT_VIEW,
  type FromWorker,
  type MapDef,
  type MissionSetup,
  type Speed,
  type TickEvents,
  type ToWorker,
  type View,
} from '../bridge/protocol';
import { TickSchedule } from './tickSchedule';

/** Weight of the newest sample in the step-time average. */
const STEP_MS_SMOOTHING = 0.1;

/** What a battle is built from besides its mission: kept for a restart. */
type Ground = { content: ContentDef; map: MapDef; seed: bigint };

type Running = {
  kind: 'running';
  sim: SimHandle;
  ground: Ground;
  schedule: TickSchedule;
  timer: ReturnType<typeof setTimeout>;
  stepMs: number;
  /** The tick the next step starts at. */
  tick: number;
  /** Commands waiting for the next step. */
  queued: Command[];
  /** Events of the steps since the last snapshot. */
  events: TickEvents[];
};

type Host = { kind: 'idle'; speed: Speed } | Running | { kind: 'failed' };

let host: Host = { kind: 'idle', speed: 1 };
/** The picture the snapshots show; the client's choice, kept across start-up. */
let view: View = DEFAULT_VIEW;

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

async function start(ground: Ground, mission: MissionSetup, speed: Speed): Promise<void> {
  await init();
  run(ground, mission, speed);
}

/** Builds a battle and starts its clock; `ready` and the first snapshot go out. */
function run(ground: Ground, mission: MissionSetup, speed: Speed): void {
  // Throws with the sim's problems, one per line, if it rejects the content, map or mission.
  const sim = new SimHandle(ground.content, ground.map, mission, ground.seed);
  const schedule = new TickSchedule(performance.now(), ticksPerSecond(), speed);
  const status = sim.status();
  host = {
    kind: 'running',
    sim,
    ground,
    schedule,
    timer: setTimeout(wake, schedule.tickMs),
    stepMs: 0,
    tick: status.tick,
    queued: [],
    events: [],
  };
  post({ kind: 'ready', status, layout: snapshotLayout(), speed, catalog: sim.catalog() });
  postSnapshot(host);
}

function wake(): void {
  if (host.kind !== 'running') return;
  try {
    const ticks = host.schedule.take(performance.now());
    for (let i = 0; i < ticks; i++) {
      const commands = host.queued;
      host.queued = [];
      const before = performance.now();
      // The events the view may get: a death in its fog isn't reported to it.
      const output = host.sim.step(commands, view);
      const ms = performance.now() - before;
      host.stepMs += (ms - host.stepMs) * STEP_MS_SMOOTHING;
      if (output.events.length > 0) host.events.push({ tick: host.tick, events: output.events });
      host.tick += 1;
    }
    if (ticks > 0) postSnapshot(host);
    host.timer = setTimeout(wake, host.schedule.msUntilNext(performance.now()));
  } catch (error) {
    fail(error);
  }
}

function postSnapshot(running: Running): void {
  const bytes = running.sim.snapshot(view);
  const { speed, tickMs } = running.schedule;
  const events = running.events;
  running.events = [];
  const agents = running.sim.agentCount();
  post(
    { kind: 'snapshot', buffer: bytes.buffer as ArrayBuffer, speed, tickMs, stepMs: running.stepMs, agents, events },
    [bytes.buffer],
  );
}

/** Frees the battle and builds a new one from the same content, map and seed (plan M10,
 * Decision 13): no new WASM, no new map. */
function restart(mission: MissionSetup): void {
  if (host.kind !== 'running') return;
  clearTimeout(host.timer);
  host.sim.free();
  const { ground, schedule } = host;
  try {
    run(ground, mission, schedule.speed);
  } catch (error) {
    host = { kind: 'failed' };
    post({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
  }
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
      start({ content: message.content, map: message.map, seed: message.seed }, message.mission, host.speed).catch(fail);
      break;
    case 'setSpeed':
      setSpeed(message.speed);
      break;
    case 'setView':
      // The next snapshot (at most one tick away) shows it.
      view = message.view;
      break;
    case 'commands':
      if (host.kind === 'running') host.queued.push(...message.commands);
      break;
    case 'restart':
      restart(message.mission);
      break;
  }
};
