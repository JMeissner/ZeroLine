// Native vs. WASM determinism check: step the same simulation in both and compare
// state_hash after every tick. Run `npm run build:wasm` first.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SEED = 42n;
const TICKS = 1000;

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const wasmDir = join(root, 'client', 'src', 'generated', 'sim-wasm');

function fail(message) {
  console.error(`test:determinism: ${message}`);
  process.exit(1);
}

function nativeHashes() {
  const result = spawnSync(
    'cargo',
    ['run', '--quiet', '-p', 'harness', '--release', '--', 'hash', '--seed', String(SEED), '--ticks', String(TICKS)],
    { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 64 * 1024 * 1024 },
  );
  if (result.error) fail(`could not run cargo: ${result.error.message}`);
  if (result.status !== 0) fail(`harness exited with code ${result.status}`);
  return result.stdout.trim().split(/\r?\n/);
}

async function wasmHashes() {
  const wasm = await import(pathToFileURL(join(wasmDir, 'sim_wasm.js')).href);
  wasm.initSync({ module: readFileSync(join(wasmDir, 'sim_wasm_bg.wasm')) });
  const sim = new wasm.SimHandle(SEED);
  const hashes = [];
  for (let i = 0; i < TICKS; i++) {
    sim.step();
    hashes.push(BigInt.asUintN(64, sim.stateHash()).toString(16).padStart(16, '0'));
  }
  sim.free();
  return hashes;
}

const native = nativeHashes();
const wasm = await wasmHashes();

if (native.length !== TICKS) fail(`native run produced ${native.length} hashes, expected ${TICKS}`);
const firstDiff = native.findIndex((hash, i) => hash !== wasm[i]);
if (firstDiff !== -1) {
  fail(`diverged at tick ${firstDiff + 1}: native ${native[firstDiff]}, wasm ${wasm[firstDiff]}`);
}
console.log(`test:determinism: ${TICKS}/${TICKS} ticks match (seed ${SEED})`);
