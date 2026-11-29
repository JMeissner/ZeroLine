// Native vs. WASM determinism check: run the same map, setup and seed in both, and compare
// state_hash at tick 0 (which covers the map) and after every tick. Also reports the WASM
// step time.
// Run `npm run build:wasm` first.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SEED = 42n;
const TICKS = 1000;
const MAP = 'content/maps/river-town.json';
const SETUP = 'content/debug/wander.json';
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
  args.push('--map', MAP, '--setup', SETUP, '--seed', String(SEED), '--ticks', String(TICKS));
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
  const map = JSON.parse(readFileSync(join(root, MAP), 'utf8'));
  const setup = JSON.parse(readFileSync(join(root, SETUP), 'utf8'));
  const sim = new wasm.SimHandle(map, setup, SEED);
  const hashes = [hex(sim.stateHash())];
  const stepMs = [];
  for (let i = 0; i < TICKS; i++) {
    const start = performance.now();
    sim.step();
    stepMs.push(performance.now() - start);
    hashes.push(hex(sim.stateHash()));
  }
  const agents = sim.status().agentCount;
  sim.free();
  return { hashes, stepMs, agents };
}

const native = nativeHashes();
const { hashes: wasm, stepMs, agents } = await wasmRun();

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
console.log(`test:determinism: ${TICKS + 1}/${TICKS + 1} hashes match (${MAP}, tick 0–${TICKS}, seed ${SEED}, ${agents} agents)`);
console.log(`test:determinism: WASM step ${mean.toFixed(2)} ms mean, ${worst.toFixed(2)} ms worst`);
if (mean > BUDGET_MS) {
  console.warn(`test:determinism: warning: mean step time is over the ${BUDGET_MS} ms budget`);
}
