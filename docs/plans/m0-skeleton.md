# M0: Project skeleton — detailed plan

## Context

The repo has only `CLAUDE.md` and `docs/`. [implementation-plan.md](../implementation-plan.md) says each milestone gets a detailed plan before work starts. This is the plan for M0.

**M0 is done when** a blank game screen loads in the browser and in Electron and shows a value that `sim.wasm` computed in a Web Worker. Also, `npm run check` passes: lint, cargo test, Vitest, the determinism test and the e2e test.

M0 builds **plumbing only**, with the same shape as the final architecture: the workspace, crate boundaries, the WASM build with generated TS types, the worker, the bridge, React and Pixi on separate trees, Electron, and every npm script. The game logic stays trivial. The core building blocks (rng, math, grid, `World` stores, snapshots, the tick loop) belong to M1 and are not built here.

**Environment found:** Node v26.10, npm 11.19, git, Visual Studio Build Tools 2026 (MSVC), winget. **Rust is not installed.** wasm-bindgen-cli and wasm-opt are not installed either.

## Status: done (2026-11-29)

`npm run check` passes: clippy, rustfmt, eslint and depcruise are clean. Rust tests 6/6, Vitest 3/3, determinism 1000/1000 ticks, and the e2e test passes on web and Electron.

Where the implementation differs from the plan below:
- **Toolchain:** Rust 1.100.1 is pinned in `rust-toolchain.toml`. The crates use edition 2024, not 2021.
- **TypeScript is pinned to `~6.0`.** TS 7 is out, but `typescript-eslint` only supports `<6.1`.
- **tsify 0.5.8 deprecates `into_wasm_abi`.** `status()` returns `Result<Ts<SimStatus>, JsError>` instead.
- **Electron dev mode uses a `--dev-url=<url>` argument**, not an env var, so the npm script works the same on every OS.
- **`worker/` may import `generated/` as well as `bridge/`.** The worker is the sim host that loads `sim.wasm`.
- **Electron 45 downloads its binary on first launch** (or with `npx install-electron`), not in a postinstall script.

---

## Step 0: Toolchain prerequisites

- Install rustup with `winget install Rustlang.Rustup` (stable, MSVC host).
- Add `rust-toolchain.toml` at the root: channel `stable` (pinned to the current version at implementation time), components `clippy` and `rustfmt`, target `wasm32-unknown-unknown`.
- Install wasm-bindgen-cli with `cargo install wasm-bindgen-cli --version <exact crate version> --locked`. The CLI version must match the `wasm-bindgen` crate version exactly, so the build script checks this and fails with a clear message if they differ.
- wasm-opt comes from the `binaryen` npm devDependency, so nothing is installed system-wide.
- Install the Playwright browser with `npx playwright install chromium`.

## Step 1: Repo root

- `Cargo.toml`: a workspace with `crates/sim`, `crates/sim-wasm` and `crates/harness`, `resolver = "2"`, and `[workspace.lints]` (clippy `pedantic` at warn level, with a few noisy lints allowed, and `unsafe_code = "forbid"`). Release profile: `opt-level = 3`, `lto = true`, `codegen-units = 1`.
- `package.json`: private, npm workspaces `client` and `desktop`, and all scripts (see Step 7).
- `.gitignore`: `target/`, `node_modules/`, `dist/`, `client/src/generated/`, `test-results/`, `playwright-report/`, `desktop/out/`.
- `.editorconfig` and `rustfmt.toml` (defaults, edition 2021).

## Step 2: `crates/sim`: the pure core, minimal

Only the files M0 needs. The other modules in architecture §4.1 come with the milestone that uses them.

```
crates/sim/
  Cargo.toml        deps: none (serde comes in M1 with Command)
  clippy.toml       determinism guard rails (below)
  src/lib.rs        pub struct Sim; new(seed), step(), tick(), state_hash()
  src/core/mod.rs
  src/core/clock.rs Tick(u32) newtype; advance()
  src/core/hash.rs  FNV-1a 64-bit hasher (deterministic, no std Hasher/RandomState)
```

- `Sim::new(seed: u64)` stores the seed and `Tick(0)`. `step()` advances the clock. `state_hash()` returns FNV-1a over (seed, tick). This is the M0 stand-in for the full signature in architecture §2.4. M1 widens it to `new(content, map, setup, seed)` and `step(&[Command]) -> TickOutput` once those types exist. Building them as empty placeholders now would be abstraction without a use.
- `clippy.toml` (crate-local; clippy finds it from the crate's manifest directory):
  - `disallowed-types`: `std::collections::HashMap`, `std::collections::HashSet`
  - `disallowed-methods`: `std::time::Instant::now`, `std::time::SystemTime::now`, `std::thread::spawn`, and `f32::{sin, cos, tan, atan2, exp, ln, powf}` plus their `f64` versions
  - M1's `core/math.rs` is the one place that uses `#[allow]` for these.
- Unit tests in `lib.rs`: the hash changes every tick, the same seed gives the same hash sequence, and different seeds give different hashes.

## Step 3: `crates/sim-wasm`: the thin wrapper and generated types

- `crate-type = ["cdylib", "rlib"]`. Deps: `sim`, `wasm-bindgen`, `serde`, `tsify` with the `js` feature, and `serde-wasm-bindgen` only if tsify needs it. If upstream `tsify` doesn't support the current wasm-bindgen, use `tsify-next`; decide at implementation time.
- Exports:
  - `#[wasm_bindgen] pub struct SimHandle(Sim)` with `new(seed: u64)`, `step()`, `state_hash() -> u64` (a JS `bigint`), and `status() -> SimStatus`.
  - `#[derive(Tsify, Serialize)] #[tsify(into_wasm_abi)] pub struct SimStatus { tick: u32, state_hash: String /* hex */ }`. This is the first generated TS type. It proves the type pipeline works end to end.
- No logic here, only conversions.

## Step 4: `crates/harness`: the native CLI

- `clap` (derive) with one subcommand for now: `harness hash --seed <u64> --ticks <n>`. It prints one hex `state_hash` per tick to stdout.
- The later subcommands (`battle`, `replay`, `sweep`, `bench`, `import-map`) are added in their own milestones.

## Step 5: The WASM build script, `scripts/build-wasm.mjs`

It's a cross-platform Node script, so it doesn't depend on PowerShell or bash. `npm run build:wasm` runs these steps:
1. `cargo build -p sim-wasm --release --target wasm32-unknown-unknown`
2. Check that `wasm-bindgen --version` matches the `wasm-bindgen` version in `Cargo.lock`.
3. `wasm-bindgen --target web --out-dir client/src/generated/sim-wasm target/wasm32-unknown-unknown/release/sim_wasm.wasm`
4. `wasm-opt -O3` (from `binaryen`) on `sim_wasm_bg.wasm`, in place.

One `--target web` build serves all three consumers: Vite (the browser), Electron (the same bundle) and Node (the determinism test, through `initSync({ module: bytes })`).

## Step 6: `client/`: Vite + TS + React + Pixi + Zustand

```
client/
  package.json, vite.config.ts, tsconfig.json, index.html, vitest.config.ts
  src/main.tsx                 entry → app/start
  src/app/start.ts             wiring: create SimClient, mount Pixi Renderer, mount React UI, store updates
  src/bridge/protocol.ts       discriminated unions: ToWorker = {kind:'init', seed} ; FromWorker = {kind:'ready', status} | {kind:'error', message}
  src/bridge/SimClient.ts      interface SimClient { start(seed): void; onStatus(cb): Unsubscribe; dispose() }
  src/bridge/WorkerSimClient.ts  spawns worker via new Worker(new URL('../worker/sim.worker.ts', import.meta.url), {type:'module'})
  src/bridge/FakeSimClient.ts  for tests (the second implementation that justifies the interface)
  src/worker/sim.worker.ts     await init(); new SimHandle(seed); step ×100; postMessage({kind:'ready', status})
  src/state/store.ts           Zustand: { sim: {kind:'loading'} | {kind:'ready', status} | {kind:'failed', message} }; setters only
  src/render/Renderer.ts       PixiJS v8 Application, full-window canvas, background colour; nothing else yet
  src/ui/App.tsx               React overlay root
  src/ui/SimStatusBadge.tsx    shows "sim.wasm · tick 100 · 0x…" or loading/failed (data-testid="sim-status")
  src/generated/               build:wasm output (gitignored)
```

- The sim state in the store is one discriminated union, not `isLoading` plus `error` flags (code rule 1).
- React and Pixi mount into sibling DOM nodes: a `#battlefield` canvas, and a `#ui` overlay with `pointer-events: none` except on its widgets.
- Vite config: `worker.format = 'es'` and `base: './'`, so that relative asset URLs work under Electron's custom protocol. No COOP/COEP headers are needed (architecture §5).
- **Lint:**
  - `eslint.config.js` (flat config) with `typescript-eslint` and `eslint-plugin-react-hooks`.
  - `.dependency-cruiser.cjs` with these rules:
    - `render`, `ui` and `tools` must not import each other.
    - Only `bridge` may import `generated/`.
    - Nothing imports `app` except `main.tsx`.
    - No circular imports.
  - Rules for folders that don't exist yet (`tools`, `events`, `content`) are written now, so they apply from day one.
- **Vitest** (jsdom + @testing-library/react): with a `FakeSimClient` reporting a status, the wiring updates the store, and `SimStatusBadge` renders the tick and hash. A second test covers the failed state.

## Step 7: npm scripts (root `package.json`)

| Script | Does |
|---|---|
| `build:wasm` | `node scripts/build-wasm.mjs` |
| `dev` | `build:wasm`, then `vite` in client |
| `build` | `build:wasm`, then `vite build` in client, then tsc in desktop |
| `dev:desktop` | Electron against the Vite dev server URL |
| `start:desktop` | Electron loading `client/dist` through the `app://` protocol |
| `lint` | `eslint`, `depcruise client/src`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` |
| `test` | `vitest run` (client) |
| `test:rust` | `cargo test --workspace` |
| `test:determinism` | `node scripts/determinism.mjs` |
| `test:e2e` | `playwright test` (web + Electron projects) |
| `check` | `build`, then lint, test:rust, test, test:determinism, test:e2e, in that order; stops at the first failure |

## Step 8: `desktop/`: the Electron shell

- `desktop/src/main.ts`, compiled with `tsc` to `desktop/out/`. No bundler.
- Prod: `protocol.registerSchemesAsPrivileged([{ scheme: 'app', privileges: { standard, secure, supportFetchAPI } }])`, then `protocol.handle('app', …)`, which serves files from `client/dist`, then `loadURL('app://zeroline/index.html')`. This avoids the `file://` problems with module workers and fetching `.wasm` files.
- Dev: if `ZEROLINE_DEV_URL` is set, `loadURL` uses it.
- Window settings: `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`. No preload until something needs one.
- Packaging (electron-builder, Steam) is out of scope for M0.

## Step 9: The determinism test, `scripts/determinism.mjs`

1. Run `cargo run -p harness --release -- hash --seed 42 --ticks 1000` and capture its 1,000 hashes.
2. In Node, load `client/src/generated/sim-wasm/sim_wasm.js` and call `initSync` with the `.wasm` bytes. Create `SimHandle(42n)`, then step and collect `state_hash()` as hex, 1,000 times.
3. Compare tick by tick. On a mismatch, report the first diverging tick and exit 1.

With M0's trivial state this is mostly a plumbing test. M1 reuses the same script once the state is real.

## Step 10: The e2e smoke test (Playwright)

`e2e/` at the root, with `playwright.config.ts` defining two projects:
- **web:** `webServer` runs `vite preview` on the built client. The test opens the page, waits for `[data-testid=sim-status]` to contain `tick 100`, and checks that a canvas is present.
- **electron:** uses `_electron.launch({ args: ['desktop/out/main.js'] })` and makes the same assertions on `firstWindow()`.

---

## Files created (representative)

`Cargo.toml`, `rust-toolchain.toml`, `package.json`, `scripts/build-wasm.mjs`, `scripts/determinism.mjs`, `crates/sim/src/lib.rs`, `crates/sim/clippy.toml`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/main.rs`, `client/src/app/start.ts`, `client/src/bridge/*`, `client/src/worker/sim.worker.ts`, `client/src/ui/SimStatusBadge.tsx`, `client/.dependency-cruiser.cjs`, `desktop/src/main.ts`, `e2e/smoke.spec.ts`, `playwright.config.ts`.


## Verification

1. `cargo test --workspace`: the sim unit tests pass.
2. `npm run build:wasm`: `client/src/generated/sim-wasm/` contains `sim_wasm.js`, `sim_wasm_bg.wasm` and a `.d.ts` that includes the generated `SimStatus` type.
3. `npm run dev`, then open the URL: a full-window Pixi canvas with the badge "sim.wasm · tick 100 · 0x…". DevTools shows the worker thread running.
4. `npm run build && npm run start:desktop`: the same screen in an Electron window.
5. `npm run test:determinism`: 1,000 of 1,000 ticks match.
6. Introduce a deliberate `HashMap` or `f32::sin` in `sim`, and `npm run lint` fails. Add an import from `ui` to `render`, and depcruise fails. Revert both.
7. `npm run check` passes from a clean clone (after Step 0).
