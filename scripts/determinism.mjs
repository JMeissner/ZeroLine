// Native vs. WASM determinism check: run the same replay (seed + content + map + setup +
// command log) in both, and compare state_hash at tick 0 (which covers the content and the
// map) and after every tick. The log sends a squad into the Town hall, moves one, sends one
// on an assault and blows two bridges, so commands cross the WASM boundary and flow fields
// are rebuilt; the two armies fight (fog, aim, hit rolls, deaths, blasts, cover, seats,
// morale, routs and cascades). Also reports the WASM step time, which includes passing the tick's
// events (shots) to JS.
// Run `npm run build:wasm` first.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SEED = 42n;
const TICKS = 2000;
const CONTENT = 'content';
const MAP = 'content/maps/river-town.json';
const SETUP = 'content/debug/river-crossing.json';
const COMMANDS = 'content/debug/river-crossing.commands.json';
const BUDGET_MS = 12; // per tick in WASM at 3,000 agents (architecture §7)

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const wasmDir = join(root, 'client', 'src', 'generated', 'sim-wasm');

function fail(message) {
  console.error(`test:determinism: ${message}`);
  process.exit(1);
}

function hex(hash) {
  return BigInt.asUintN(64, hash).toString(16).padStart(16, '0');
}

function nativeHashes() {
  const args = ['run', '--quiet', '-p', 'harness', '--release', '--', 'hash'];
  args.push('--content', CONTENT, '--map', MAP, '--setup', SETUP, '--commands', COMMANDS);
  args.push('--seed', String(SEED), '--ticks', String(TICKS));
  const result = spawnSync('cargo', args, {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) fail(`could not run cargo: ${result.error.message}`);
  if (result.status !== 0) fail(`harness exited with code ${result.status}`);
  return result.stdout.trim().split(/\r?\n/);
}

async function wasmRun() {
  const wasm = await import(pathToFileURL(join(wasmDir, 'sim_wasm.js')).href);
  wasm.initSync({ module: readFileSync(join(wasmDir, 'sim_wasm_bg.wasm')) });
  const read = (path) => JSON.parse(readFileSync(join(root, path), 'utf8'));
  const content = {
    units: read(`${CONTENT}/units.json`),
    weapons: read(`${CONTENT}/weapons.json`),
    movement: read(`${CONTENT}/movement.json`),
    combat: read(`${CONTENT}/combat.json`),
    behavior: read(`${CONTENT}/behavior.json`),
  };
  const log = read(COMMANDS);
  const sim = new wasm.SimHandle(content, read(MAP), read(SETUP), SEED);
  const hashes = [hex(sim.stateHash())];
  const stepMs = [];
  let mostShots = 0;
  const startAgents = sim.status().agentCount;
  for (let tick = 0; tick < TICKS; tick++) {
    const commands = log.filter((entry) => entry.tick === tick).map((entry) => entry.command);
    const start = performance.now();
    const output = sim.step(commands);
    stepMs.push(performance.now() - start);
    let shots = 0;
    for (const event of output.events) {
      if (event.kind === 'commandRejected') fail(`tick ${tick}: command rejected: ${event.reason}`);
      if (event.kind === 'shot') shots++;
    }
    mostShots = Math.max(mostShots, shots);
    hashes.push(hex(sim.stateHash()));
  }
  const agents = sim.status().agentCount;
  sim.free();
  return { hashes, stepMs, agents, startAgents, mostShots };
}

const native = nativeHashes();
const { hashes: wasm, stepMs, agents, startAgents, mostShots } = await wasmRun();

if (native.length !== TICKS + 1) fail(`native run produced ${native.length} hashes, expected ${TICKS + 1}`);
if (native[0] !== wasm[0]) {
  fail(`diverged at tick 0 (map or setup loads differently): native ${native[0]}, wasm ${wasm[0]}`);
}
const firstDiff = native.findIndex((hash, i) => hash !== wasm[i]);
if (firstDiff !== -1) {
  fail(`diverged at tick ${firstDiff}: native ${native[firstDiff]}, wasm ${wasm[firstDiff]}`);
}

const mean = stepMs.reduce((a, b) => a + b, 0) / stepMs.length;
const worst = Math.max(...stepMs);
const worstTick = stepMs.indexOf(worst);
const commandTicks = [...new Set(JSON.parse(readFileSync(join(root, COMMANDS), 'utf8')).map((e) => e.tick))];
const atCommands = commandTicks.map((t) => `tick ${t}: ${stepMs[t]?.toFixed(2)} ms`).join(', ');
console.log(`test:determinism: ${TICKS + 1}/${TICKS + 1} hashes match (${SETUP} on ${MAP}, ${COMMANDS}, tick 0–${TICKS}, seed ${SEED}, ${startAgents} → ${agents} agents, up to ${mostShots} shots a tick)`);
console.log(`test:determinism: WASM step ${mean.toFixed(2)} ms mean, ${worst.toFixed(2)} ms worst (tick ${worstTick})`);
console.log(`test:determinism: WASM steps with commands: ${atCommands}`);
if (mean > BUDGET_MS) {
  console.warn(`test:determinism: warning: mean step time is over the ${BUDGET_MS} ms budget`);
}
