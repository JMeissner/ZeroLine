// Builds sim.wasm (the game) and map.wasm (the map editor) and their generated TypeScript
// types into client/src/generated/sim-wasm and client/src/generated/map-wasm.
// cargo (wasm32) → wasm-bindgen (--target web) → wasm-opt (from the `binaryen` npm package).
// Built with WebAssembly SIMD (simd128: every current browser and Node), so loops over
// grids and agents can use 128-bit lanes; `--no-simd` builds without it, to compare.
// SIMD here is fixed-width IEEE arithmetic (not relaxed SIMD), so the results are the same
// bits as without it: `test:determinism` checks.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
/** Each crate builds into client/src/generated/<crate>. */
const CRATES = ['sim-wasm', 'map-wasm'];

const SIMD = !process.argv.includes('--no-simd');

function run(cmd, args, env = process.env) {
  const result = spawnSync(cmd, args, { cwd: root, stdio: 'inherit', env });
  if (result.error) fail(`could not run ${cmd}: ${result.error.message}`);
  if (result.status !== 0) fail(`${cmd} exited with code ${result.status}`);
}

function fail(message) {
  console.error(`build:wasm: ${message}`);
  process.exit(1);
}

function lockedVersion(crate) {
  const lock = readFileSync(join(root, 'Cargo.lock'), 'utf8');
  const match = lock.match(new RegExp(`name = "${crate}"\\r?\\nversion = "([^"]+)"`));
  if (!match) fail(`${crate} not found in Cargo.lock`);
  return match[1];
}

function checkWasmBindgenVersion() {
  const expected = lockedVersion('wasm-bindgen');
  const result = spawnSync('wasm-bindgen', ['--version'], { encoding: 'utf8' });
  if (result.error) {
    fail(`wasm-bindgen CLI not found. Install it with:\n  cargo install wasm-bindgen-cli --version ${expected} --locked`);
  }
  const actual = result.stdout.trim().split(/\s+/)[1];
  if (actual !== expected) {
    fail(`wasm-bindgen CLI is ${actual}, but Cargo.lock has ${expected}. Install the matching CLI with:\n  cargo install wasm-bindgen-cli --version ${expected} --locked`);
  }
}

const rustflags = [process.env.CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS, SIMD ? '-C target-feature=+simd128' : '']
  .filter(Boolean)
  .join(' ');
run('cargo', ['build', ...CRATES.flatMap((c) => ['-p', c]), '--release', '--target', 'wasm32-unknown-unknown'], {
  ...process.env,
  CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS: rustflags,
});
checkWasmBindgenVersion();
const wasmOpt = join(dirname(createRequire(import.meta.url).resolve('binaryen/package.json')), 'bin', 'wasm-opt');
for (const crate of CRATES) {
  const stem = crate.replace('-', '_');
  const outDir = join(root, 'client', 'src', 'generated', crate);
  const wasmIn = join(root, 'target', 'wasm32-unknown-unknown', 'release', `${stem}.wasm`);
  const wasmOut = join(outDir, `${stem}_bg.wasm`);
  run('wasm-bindgen', ['--target', 'web', '--out-dir', outDir, wasmIn]);
  const features = SIMD ? ['--enable-simd'] : [];
  run(process.execPath, [wasmOpt, '-O3', ...features, '--enable-bulk-memory', '--enable-nontrapping-float-to-int', '--enable-sign-ext', '--enable-mutable-globals', '--enable-reference-types', '--enable-multivalue', wasmOut, '-o', wasmOut]);
  console.log(`build:wasm: wrote ${outDir}`);
}
