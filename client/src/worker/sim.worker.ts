// Sim host: loads sim.wasm, runs the fixed-rate tick loop at the chosen speed, and posts
// one snapshot per wake-up, for the chosen view. The sim never learns the speed; it always
// steps 50 ms. Commands that arrive between wake-ups go into the first step of the next
// one; each step's events go out stamped with its tick, filtered for the chosen view. The
// pause menu stops the clock (plan M11.1, Decision 6): no steps and no snapshots until it's
// resumed, and no burst of missed ticks then. A restart keeps the clock as it was.
import init, { SimHandle, snapshotLayout, ticksPerSecond } from '../generated/sim-wasm/sim_wasm';
import {
  type Clock,
  type Command,
  type ContentDef,
  DEFAULT_VIEW,
  type FromWorker,
  type MapDef,
  type MissionSetup,
  type TickEvents,
  type ToWorker,
  type View,
} from '../bridge/protocol';
import { TickSchedule } from './tickSchedule';

/** Weight of the newest sample in the step-time average. */
const STEP_MS_SMOOTHING = 0.1;
/** The longest a paused worker sleeps between looks at its clock. */
const MAX_WAIT_MS = 1000;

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

/** Before the first battle (its clock as it will start), running, or failed (with what a
 * restart needs, once known). */
type Host = { kind: 'idle'; clock: Clock } | Running | { kind: 'failed'; ground: Ground | undefined; clock: Clock };

let host: Host = { kind: 'idle', clock: { kind: 'running', speed: 1 } };
/** The picture the snapshots show; the client's choice, kept across start-up. */
let view: View = DEFAULT_VIEW;

function post(message: FromWorker, transfer: Transferable[] = []): void {
  self.postMessage(message, { transfer });
}

function clockOf(h: Host): Clock {
  return h.kind === 'running' ? h.schedule.clock : h.clock;
}

function fail(error: unknown, ground?: Ground): void {
  const clock = clockOf(host);
  const kept = host.kind === 'running' ? host.ground : host.kind === 'failed' ? host.ground : ground;
  if (host.kind === 'running') {
    clearTimeout(host.timer);
    host.sim.free();
  }
  host = { kind: 'failed', ground: kept, clock };
  post({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
}

async function start(ground: Ground, mission: MissionSetup, clock: Clock): Promise<void> {
  await init();
  try {
    run(ground, mission, clock);
  } catch (error) {
    fail(error, ground);
  }
}

/** Builds a battle with its clock as given; `ready` and the first snapshot go out. */
function run(ground: Ground, mission: MissionSetup, clock: Clock): void {
  // Throws with the sim's problems, one per line, if it rejects the content, map or mission.
  const sim = new SimHandle(ground.content, ground.map, mission, ground.seed);
  const schedule = new TickSchedule(performance.now(), ticksPerSecond(), clock.speed);
  if (clock.kind === 'paused') schedule.pause();
  const status = sim.status();
  host = {
    kind: 'running',
    sim,
    ground,
    schedule,
    timer: setTimeout(wake, Math.min(schedule.msUntilNext(performance.now()), MAX_WAIT_MS)),
    stepMs: 0,
    tick: status.tick,
    queued: [],
    events: [],
  };
  post({ kind: 'ready', status, layout: snapshotLayout(), clock: schedule.clock, catalog: sim.catalog() });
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
    host.timer = setTimeout(wake, Math.min(host.schedule.msUntilNext(performance.now()), MAX_WAIT_MS));
  } catch (error) {
    fail(error);
  }
}

function postSnapshot(running: Running): void {
  const bytes = running.sim.snapshot(view);
  const { tickMs } = running.schedule;
  const events = running.events;
  running.events = [];
  const agents = running.sim.agentCount();
  post(
    { kind: 'snapshot', buffer: bytes.buffer as ArrayBuffer, clock: running.schedule.clock, tickMs, stepMs: running.stepMs, agents, events },
    [bytes.buffer],
  );
}

/** Frees the battle and builds a new one from the same content and map (plan M10,
 * Decision 13): no new WASM, no new map. Each battle has its own seed. */
function restart(mission: MissionSetup, seed: bigint): void {
  const clock = clockOf(host);
  const held = host.kind === 'running' || host.kind === 'failed' ? host.ground : undefined;
  if (!held) return;
  const ground = { ...held, seed };
  if (host.kind === 'running') {
    clearTimeout(host.timer);
    host.sim.free();
  }
  try {
    run(ground, mission, clock);
  } catch (error) {
    fail(error, ground);
  }
}

/** A new speed or pause state; the client hears of it at once. */
function setClock(change: (clock: Clock) => Clock): void {
  const next = change(clockOf(host));
  switch (host.kind) {
    case 'idle':
    case 'failed':
      host = { ...host, clock: next };
      break;
    case 'running': {
      const now = performance.now();
      host.schedule.setSpeed(next.speed, now);
      if (next.kind === 'paused') host.schedule.pause();
      else host.schedule.resume(now);
      clearTimeout(host.timer);
      host.timer = setTimeout(wake, Math.min(host.schedule.msUntilNext(now), MAX_WAIT_MS));
      break;
    }
  }
  post({ kind: 'clock', clock: clockOf(host) });
}

self.onmessage = (event: MessageEvent<ToWorker>) => {
  const message = event.data;
  switch (message.kind) {
    case 'init':
      if (host.kind !== 'idle') return;
      start({ content: message.content, map: message.map, seed: message.seed }, message.mission, host.clock).catch(fail);
      break;
    case 'setSpeed':
      setClock((clock) => ({ ...clock, speed: message.speed }));
      break;
    case 'setPaused':
      setClock((clock) => ({ ...clock, kind: message.paused ? 'paused' : 'running' }));
      break;
    case 'setView':
      // The next snapshot (at most one tick away) shows it.
      view = message.view;
      break;
    case 'commands':
      if (host.kind === 'running') host.queued.push(...message.commands);
      break;
    case 'restart':
      restart(message.mission, message.seed);
      break;
  }
};
