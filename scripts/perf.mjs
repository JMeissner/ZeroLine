// The tick's cost in WASM over a whole mission: what the browser's worker pays.
//
//   node scripts/perf.mjs <mission.json> [--defense <defense.json>] [--seed 42] [--prep 30]
//                         [--seconds <assault seconds>] [--window 60] [--set <path>=<value> …]
//                         [--scale <factor>]
//
// Places the defense (as Load example defense does), runs the prep for `--prep` s, starts the
// assault and runs it to the end of the battle or `--seconds` (default: the objective's). Each
// tick it times the step and the defender's snapshot (`DEFAULT_VIEW`, what the client draws),
// and prints, per `--window` seconds of game time: the agents, the step's mean, 95th
// percentile and worst, and the snapshot's mean; then the totals, and the ticks over the 12 ms
// budget (architecture §7). `--set` changes a mission value first (`attack.interval=60`,
// `attack.waves.0.groups.0.count=12`); `--scale 2` doubles every wave group (a stress test
// beyond the mission). Run `npm run build:wasm` first; the map is the
// mission's folder (`content/missions/<map>/…`) or `--map`.
import { readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';

const BUDGET_MS = 12;
const TICKS_PER_SECOND = 20;
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const wasmDir = join(root, 'client', 'src', 'generated', 'sim-wasm');
const read = (path) => JSON.parse(readFileSync(join(root, path), 'utf8'));

function parseArgs(argv) {
  const args = { seed: 42n, prep: 30, window: 60, set: [], scale: 1 };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const next = () => argv[++i];
    if (a === '--defense') args.defense = next();
    else if (a === '--map') args.map = next();
    else if (a === '--seed') args.seed = BigInt(next());
    else if (a === '--prep') args.prep = Number(next());
    else if (a === '--seconds') args.seconds = Number(next());
    else if (a === '--window') args.window = Number(next());
    else if (a === '--set') args.set.push(next());
    else if (a === '--scale') args.scale = Number(next());
    else if (!args.mission) args.mission = a;
    else throw new Error(`unknown argument ${a}`);
  }
  if (!args.mission) throw new Error('usage: node scripts/perf.mjs <mission.json> [--defense <file>] …');
  args.map ??= `content/maps/${basename(dirname(args.mission))}.json`;
  return args;
}

function setPath(obj, path, raw) {
  const keys = path.split('.');
  let at = obj;
  for (const k of keys.slice(0, -1)) at = at[k];
  const value = Number.isNaN(Number(raw)) ? raw : Number(raw);
  at[keys.at(-1)] = value;
}

function content() {
  const names = ['units', 'weapons', 'movement', 'combat', 'behavior', 'structures', 'orders', 'territory', 'doctrines', 'abilities'];
  return Object.fromEntries(names.map((n) => [n, read(`content/${n}.json`)]));
}

function stats(values) {
  if (values.length === 0) return { mean: 0, p95: 0, max: 0 };
  const sorted = [...values].sort((a, b) => a - b);
  const mean = values.reduce((s, v) => s + v, 0) / values.length;
  return { mean, p50: sorted[Math.floor(sorted.length * 0.5)], p95: sorted[Math.floor(sorted.length * 0.95)], p99: sorted[Math.floor(sorted.length * 0.99)], max: sorted.at(-1) };
}

const ms = (v) => v.toFixed(2).padStart(6);

const args = parseArgs(process.argv.slice(2));
const mission = read(args.mission);
for (const s of args.set) {
  const [path, value] = s.split('=');
  setPath(mission, path, value);
}
if (args.defense) mission.start.defense = read(args.defense);
if (args.scale !== 1) {
  for (const wave of mission.attack.waves) {
    for (const group of wave.groups) group.count = Math.max(1, Math.round(group.count * args.scale));
  }
}
const seconds = args.seconds ?? (mission.objective?.seconds ?? 300) + 10;

const wasm = await import(pathToFileURL(join(wasmDir, 'sim_wasm.js')).href);
wasm.initSync({ module: readFileSync(join(wasmDir, 'sim_wasm_bg.wasm')) });

const setupStart = performance.now();
const sim = new wasm.SimHandle(content(), read(args.map), mission, args.seed);
const setupMs = performance.now() - setupStart;
const view = { kind: 'side', side: 'defender' };
const prepTicks = Math.round(args.prep * TICKS_PER_SECOND);
const totalTicks = prepTicks + Math.round(seconds * TICKS_PER_SECOND);
const windowTicks = Math.round(args.window * TICKS_PER_SECOND);

console.log(`${args.mission}${args.scale !== 1 ? ` (waves ×${args.scale})` : ''} on ${args.map}, seed ${args.seed}: setup ${setupMs.toFixed(0)} ms, prep ${args.prep} s, assault up to ${seconds} s`);
console.log('  time   agents   step mean   p95    worst   snapshot mean   ticks over 12 ms');

const allStep = [];
const allSnap = [];
let over = 0;
let peak = { agents: 0, tick: 0 };
let window = { step: [], snap: [], over: 0 };
let worst = { ms: 0, tick: 0, agents: 0 };
let tick = 0;
let ended;
for (; tick < totalTicks; tick++) {
  const commands = tick === prepTicks ? [{ player: 0, order: { kind: 'startAssault' } }] : [];
  const t0 = performance.now();
  sim.step(commands, view);
  const t1 = performance.now();
  sim.snapshot(view);
  const t2 = performance.now();
  const step = t1 - t0;
  allStep.push(step);
  allSnap.push(t2 - t1);
  window.step.push(step);
  window.snap.push(t2 - t1);
  if (step > BUDGET_MS) {
    over++;
    window.over++;
  }
  const agents = sim.agentCount();
  if (agents > peak.agents) peak = { agents, tick };
  if (step > worst.ms) worst = { ms: step, tick, agents };
  if ((tick + 1) % windowTicks === 0) {
    const s = stats(window.step);
    const minutes = Math.floor((tick + 1) / TICKS_PER_SECOND / 60);
    const secs = String(Math.floor(((tick + 1) / TICKS_PER_SECOND) % 60)).padStart(2, '0');
    const label = tick < prepTicks ? 'prep' : '';
    console.log(`  ${String(minutes).padStart(2)}:${secs}  ${String(agents).padStart(6)}   ${ms(s.mean)}   ${ms(s.p95)}  ${ms(s.max)}   ${ms(stats(window.snap).mean)}          ${String(window.over).padStart(4)} ${label}`);
    window = { step: [], snap: [], over: 0 };
  }
  if (tick > prepTicks && (tick % 200 === 0)) {
    const result = sim.result();
    if (result) {
      ended = result;
      tick++;
      break;
    }
  }
}
const s = stats(allStep);
const n = stats(allSnap);
console.log('');
console.log(`ticks ${tick} · peak agents ${peak.agents} at ${(peak.tick / TICKS_PER_SECOND).toFixed(0)} s`);
console.log(`step: mean ${s.mean.toFixed(2)} ms · p50 ${s.p50.toFixed(2)} · p95 ${s.p95.toFixed(2)} · p99 ${s.p99.toFixed(2)} · worst ${s.max.toFixed(2)} ms (tick ${worst.tick}, ${worst.agents} agents)`);
console.log(`snapshot (defender): mean ${n.mean.toFixed(2)} ms · p95 ${n.p95.toFixed(2)} · worst ${n.max.toFixed(2)} ms`);
console.log(`over the ${BUDGET_MS} ms budget: ${over} ticks (${((100 * over) / tick).toFixed(2)}%)`);
if (ended) console.log(`ended: ${JSON.stringify(ended).slice(0, 200)}`);
sim.free();
