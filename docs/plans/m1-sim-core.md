# M1: Simulation core and dots on screen — detailed plan

## Context

M0 is done: the workspace, the WASM build with generated TS types, the worker, the bridge, React and Pixi on separate trees, Electron and every npm script exist. The simulation is still only a seed and a clock ([plans/m0-skeleton.md](m0-skeleton.md)).

**M1 is done when** 3,000 dots wander at 60 FPS in the browser, speed control (0.5x, 1x, 2x, 4x) works, and the native-vs-WASM determinism test passes with those 3,000 agents. `npm run check` passes.

M1 answers the first of the slice's risky questions: **can the simulation be fast and deterministic at the target scale, and does 20 Hz look smooth at 60 FPS?** So M1 builds the real shape of the core, end to end:

- the building blocks in `core/` (IDs, math, rng, clock, events, grid, spatial hash)
- `World`, `pipeline::step` and the `Sim` API
- a binary snapshot, packed once in `output.rs` and decoded without copying in the client
- the worker's fixed-rate tick loop with speed control
- an agent layer that interpolates between the last two snapshots

The agents wander. Wandering is a stand-in behavior that gives the core a realistic load (rng, trig, neighbor queries every tick). M3 replaces it with squads and flow fields.

## Status: done (2026-11-29)

`npm run check` passes: clippy, rustfmt, eslint and depcruise are clean. Rust tests 50/50 (including proptests), Vitest 20/20, determinism 1,001/1,001 hashes with 3,000 agents, and the e2e test passes on web and Electron.

Measured:

| What | Result | Budget |
|---|---|---|
| Native tick, 3,000 agents (`cargo bench`) | 0.20 ms | ≤ 5 ms |
| Native tick, 10,000 agents | 0.81 ms | — |
| Native snapshot packing, 3,000 / 10,000 | 11 µs / 39 µs | — |
| WASM tick, 3,000 agents (Node, determinism script) | 0.25 ms mean, 0.73 ms worst | ≤ 12 ms |
| Browser (Chromium, 1600×1000) | 60 fps at every speed | 60 fps |
| Tick rate at 0.5x / 1x / 2x / 4x | 10 / 20 / 40 / 80 per second | same |

Wandering is far cheaper than combat will be, so these numbers are a baseline, not proof that the budget holds in M4+.

Where the implementation differs from the plan below:
- **`Rect` is called `Bounds`** (width and height, corner at the origin), since that's all M1 needs. It derives `Tsify`, so the client uses the same type.
- **`Scalar` is declared for TypeScript** with `#[tsify::declare]`. Without it the generated types referred to an undeclared `Scalar`.
- **`Setup` comes in as `&Ts<Setup>`** and is converted with tsify's `to_rust()`, so `serde-wasm-bindgen` isn't a direct dependency.
- **`sim-wasm` also exports `ticksPerSecond()`**, so the worker's schedule doesn't repeat Rust's `20`.
- **The `ready` message doesn't carry bounds.** `app/start.ts` already has the setup and passes `setup.bounds` to the renderer.
- **`World` holds `wander` and `separation` directly** instead of a `tuning` struct.
- **A speed change doesn't re-post a snapshot.** Re-sending a tick the renderer already shows would restart its interpolation (a small hitch). The next regular snapshot, at most one tick later, reports the new speed.
- **ESLint ignores `.run/`** (the browser profile from `scripts/start-web.cmd`). ESLint doesn't read `.gitignore`, so lint failed whenever that folder existed.
- **Not checked by hand:** switching tabs for 10 seconds (Verification step 6). The catch-up cap behind it is covered by `tickSchedule.test.ts`.

---

## Decisions

These shape everything below. Each follows the M0 rule: no type or interface before its first real use.

1. **The `Sim` API after M1** is `Sim::new(&Setup, seed) -> Result<Sim, SetupError>`, `step()`, `snapshot() -> Snapshot`, `state_hash() -> u64`.
   - `Setup` is M1's stand-in for `(content, map, mission)`: bounds, population and wander tuning, loaded from `content/debug/wander.json`. M2 adds `MapDef`, M3 adds `Content`, M6 turns it into `MissionSetup`.
   - `step` takes no `Command`s yet, and returns no `TickOutput`. The first command (debug "move squad") arrives in M3, the first presentation events in M4. An empty `Command` enum now would be abstraction without a use.
   - `snapshot` takes no `viewer` yet. Fog arrives in M4.
2. **The tick speed is a host concern, not a sim concern.** The sim always steps 50 ms. The worker decides how many ticks to run per real second (10–80). The sim never learns the speed.
3. **The snapshot layout is defined once, in Rust.** `sim-wasm` exports a `snapshotLayout()` function returning a generated `SnapshotLayout` type. The worker sends it to the main thread in the `ready` message, and the TS decoder reads offsets from it. Nothing about the layout is written twice. The header also carries a version number, so a stale build fails loudly.
4. **One setup file feeds both sides of the determinism test.** The harness reads `content/debug/wander.json` with `serde_json`, the client and the Node script pass the same JSON to WASM. The state hash at tick 0 is compared first, so a setup that parses differently shows up as "diverged at tick 0", not as a mystery at tick 312.
5. **`sim` gets an optional `ts` feature** (`#[cfg_attr(feature = "ts", derive(Tsify))]`), enabled only by `sim-wasm`. Shared types such as `Setup` get generated TS types without `sim` depending on wasm-bindgen in native builds.
6. **No `Layer` interface yet.** The renderer holds one `AgentLayer` directly. The interface comes in M2 with `TerrainLayer`, its second implementation.
7. **No camera yet.** The renderer fits the bounds into the window. Pan and zoom come in M2.

---

## Step 1: Dependencies and guard rails

- `crates/sim/Cargo.toml`: `libm`, `slotmap` (no default features needed beyond `std`), `serde` (derive), optional `tsify` behind the `ts` feature. Dev-dependencies: `proptest`, `criterion` (with a `[[bench]] tick`, `harness = false`).
- `crates/sim-wasm`: enable `sim/ts`; add `serde-wasm-bindgen` if `Setup` comes in as a `JsValue` (decide at implementation time, whichever tsify 0.5.8 supports without deprecation warnings, as with `status()` in M0).
- `crates/harness`: `serde_json` with the `float_roundtrip` feature, so it parses `1.4` to the same `f64` that JavaScript does, before both cast to `f32`.
- Widen `crates/sim/clippy.toml` `disallowed-methods` to every float method whose result isn't pinned by IEEE 754 on all targets: `asin`, `acos`, `atan`, `sin_cos`, `sinh`, `cosh`, `tanh`, `hypot`, `exp2`, `exp_m1`, `ln_1p`, `log`, `log2`, `log10`, `cbrt`, `powi`, `mul_add` (f32 and f64). `sqrt`, `abs`, `floor`, `min`/`max` stay allowed.
- Add `mod_module_files = "warn"` to `[workspace.lints.clippy]` (it becomes an error through `-D warnings` in `npm run lint`), and rename `crates/sim/src/core/mod.rs` to `crates/sim/src/core.rs`. That's the only `mod.rs` in the workspace today.

## Step 2: `core/`: the building blocks

Each file gets its own unit tests. None of them knows about agents or game rules.

```
crates/sim/src/
  core.rs     (exists as core/mod.rs; renamed) declares the submodules below
crates/sim/src/core/
  clock.rs    (exists) + TICKS_PER_SECOND = 20, TICK_SECONDS: Scalar = 0.05, Duration(u32) in ticks
  hash.rs     (exists) + f32() that hashes the bit pattern, with NaN canonicalized
  math.rs     Scalar = f32, Vec2, Rect; the ONLY place that calls libm (sin, cos, atan2, exp, …)
  rng.rs      Rng: PCG32 (XSH-RR, 64-bit state), hand-written
  ids.rs      slotmap::new_key_type! { AgentId } (more IDs join as their stores appear)
  events.rs   EventQueue<T>: push, iter, drain, clear
  grid.rs     Grid<T>: width, height, cell size; get/get_mut, cell_of(Vec2), row-major iteration
  spatial.rs  SpatialHash: rebuilt every tick, for neighbor queries
```

- **`math.rs`:** `Vec2` with `+ - * /`, `dot`, `length` (via `sqrt`), `normalize_or_zero`, `from_angle`, `lerp`. `Rect` with `contains` and `clamp`. Free functions `sin`, `cos`, `atan2`, `exp` wrap `libm`. This file has the one `#[allow(clippy::disallowed_methods)]`, if it needs one at all (libm doesn't call the std methods).
- **`rng.rs`:** PCG32 is ~30 lines, its output is fixed by the reference implementation, and writing it ourselves means no crate update can ever change a replay. API: `Rng::new(seed, stream)`, `next_u32`, `next_f32` (`[0, 1)` from the top 24 bits), `range_f32(lo, hi)`, `below(n)` (unbiased, Lemire), `chance(p)`, `angle()`. Tests: the reference vectors from `pcg32-demo`, bounds of `range_f32`/`below`, and a coarse uniformity check.
- **`hash.rs`:** hashing floats by bits is deterministic, except that NaN bit patterns can differ between native and WASM. `Fnv1a::f32` maps every NaN to one canonical pattern. Systems `debug_assert!` that positions are finite, so a NaN is a bug that tests catch, not a hash mismatch to debug.
- **`spatial.rs`:** a uniform grid of buckets filled by counting sort, so there is no `HashMap` and no per-cell `Vec`:
  1. count agents per cell (`Grid<u32>`),
  2. prefix sum into cell start offsets,
  3. write `(AgentId, Vec2)` entries into one flat `Vec`, sorted by cell.

  `for_each_within(pos, radius, |id, pos| …)` visits the overlapping cells in row-major order, so the visit order is deterministic. Entries keep a copy of the position, so queries don't touch the agent store, and a system can query neighbors while it mutates agents. The cell size comes from the setup (at least the largest query radius). Test: a `proptest` that compares `for_each_within` with a brute-force scan over random positions and radii, including agents exactly on cell edges and at the bounds.
- **`events.rs`:** small on purpose. The first real queues arrive in M3 (`MapChanged`) and M4 (`Hit`, `Death`). `World.events` is added with the first one.

## Step 3: `World`, agents, systems and the pipeline

```
crates/sim/src/
  lib.rs            Sim: the public API
  setup.rs          Setup, SetupError, validation
  world.rs          World: the stores, and nothing else
  pipeline.rs       step(): the tick, in order
  forces.rs         Side, Agent, Agents (the agent store)
  behavior.rs       declares wander; pub use wander::wander
  behavior/wander.rs  M1 stand-in behavior; removed in M3
  movement.rs       move_agents: integrate, separate, keep in bounds
  output.rs         Snapshot, SnapshotLayout, pack: the layout and the packing
  testing.rs        #[cfg(test)] TestWorld builder
```

Module files follow the Rust 2018 layout: a module is `name.rs`, and it gets a `name/` directory beside it only once it has submodules. There are no `mod.rs` files (enforced by clippy, see Step 1). In M1 only `behavior` has a submodule, so that later behaviors (squad states in M5) sit next to `wander.rs`. The others stay single files until they pass about 400 lines.

- **`Setup`** (`serde::Deserialize`, optional `Tsify`):
  ```json
  {
    "bounds": { "width": 512, "height": 512 },
    "population": { "count": 3000 },
    "wander": { "speed": 1.4, "turnRate": 1.2, "edgeMargin": 10 },
    "separation": { "radius": 1.5, "strength": 2.0 },
    "spatialCellSize": 4
  }
  ```
  `Setup::validate` returns `SetupError` with a readable message: bounds positive, count ≤ 20,000, speeds and radii finite and ≥ 0, cell size ≥ separation radius.
- **`Agent`:** `side: Side`, `prev_pos: Vec2`, `pos: Vec2`, `heading: Scalar`, `desired: Vec2`. Owners: `behavior` writes `heading` and `desired`, `movement` writes `prev_pos` and `pos`. The borrow checker can't split one struct by field, so `agents.rs` documents the owners and the tests check them. If that rule gets broken in practice, split `Agents` into per-owner arrays behind the same API (architecture §4.2 allows that).
- **`Agents`:** wraps `SlotMap<AgentId, Agent>`. API: `spawn`, `get`, `iter`, `iter_mut`, `len`, `remove`. Slotmap iterates in slot order, which is deterministic.
- **`World`:** `clock`, `rng`, `bounds: Rect`, `agents`, `spatial`, `tuning` (the wander and separation values from `Setup`). `World::new` only builds empty stores. Spawning happens in `Sim::new`: `count` agents at uniform random positions with random headings, alternating `Side::Defender` and `Side::Attacker`, so the two colors are visible from M1 on.
- **`behavior::wander(agents, bounds, tuning, rng)`:** each agent turns by a random amount up to `turn_rate * TICK_SECONDS`. Inside `edge_margin` of the bounds it turns toward the center. Then `desired = from_angle(heading) * speed`. Agents are visited in store order, so rng draws happen in a fixed order.
- **`movement::move_agents(agents, spatial, bounds, tuning)`:** `prev_pos = pos`, then `pos += (desired + separation) * TICK_SECONDS`, clamped into the bounds. Separation sums a push from each neighbor within the radius, using last tick's spatial hash.
- **`pipeline::step`**, the whole tick:
  ```rust
  pub fn step(w: &mut World) {
      behavior::wander(&mut w.agents, &w.bounds, &w.tuning.wander, &mut w.rng);
      movement::move_agents(&mut w.agents, &w.spatial, &w.bounds, &w.tuning.separation);
      w.spatial.rebuild(&w.agents);
      w.clock = w.clock.next();
  }
  ```
- **`state_hash`:** FNV-1a over the clock, the rng state, and for every agent in store order: the ID (`KeyData::as_ffi`), side, `prev_pos`, `pos`, `heading`, `desired`. The spatial hash is derived from agents, so it isn't hashed.
- **`TestWorld`:** `TestWorld::new().bounds(50.0, 50.0).agent(Side::Defender, at(10.0, 10.0)).build()`. It's grown by each milestone, as architecture §7 describes.

Tests:
- wander: an agent near an edge turns inward; with `turn_rate = 0` it goes straight.
- movement: `prev_pos` equals last tick's `pos`; two overlapping agents move apart; no agent leaves the bounds (proptest over random setups and 200 ticks).
- pipeline and `Sim`: the same seed gives the same hash sequence, different seeds differ, an invalid setup returns `SetupError`.

## Step 4: The snapshot (`output.rs`)

Little-endian (every target, WASM included, is little-endian), all fields 4-byte aligned so the client can read it through typed-array views without copying:

| Offset | Field | Type |
|---|---|---|
| 0 | version (= 1) | u32 |
| 4 | tick | u32 |
| 8 | agent count | u32 |
| 12 + i·20 | prev_x, prev_y, x, y | 4 × f32 |
| 28 + i·20 | style: side in bits 0–7, visual state in bits 8–15 (always 0 in M1) | u32 |

3,000 agents make 60 KB per tick, so 4.8 MB/s at 4x. That's well within a `postMessage` transfer.

- `Sim::snapshot()` returns `Snapshot { bytes: Vec<u8> }`, packed by `output::pack`.
- `SnapshotLayout` (Tsify) carries `version`, `headerBytes`, `agentStride`, and the offset of each field. `pack` and `SnapshotLayout::CURRENT` use the same constants.
- Tests: a golden test that packs two hand-placed agents and compares exact bytes, and a test that `SnapshotLayout::CURRENT` matches what `pack` writes.

## Step 5: `sim-wasm` and `harness`

- **`SimHandle`:** `new(setup, seed)` (setup from JS, `Result<_, JsError>` with the `SetupError` message), `step()`, `stateHash()`, `status()`, and `snapshot() -> Vec<u8>`. wasm-bindgen copies the bytes once into a fresh `Uint8Array` owned by JS, which the worker then transfers. Also a free function `snapshotLayout()`.
- **`harness hash`** gains `--setup <path>` and prints the tick-0 hash first, then one per tick.
- **`crates/sim/benches/tick.rs`** (criterion): `Sim::step` with the wander setup at 3,000 and 10,000 agents. Native target is ≤ 5 ms at 3,000 (architecture §7). Expect far less, since wandering is much cheaper than combat. This bench is the baseline later milestones compare against.

## Step 6: The worker: tick loop and speed control

```
client/src/worker/
  sim.worker.ts      message pump: init, setSpeed; owns the SimHandle
  tickSchedule.ts    pure: how many ticks are due at time t (no timers, no wasm)
  tickSchedule.test.ts
```

- **`TickSchedule`** keeps an anchor `(realMs, tick)` and the speed. `due(nowMs)` returns how many ticks to run now: `floor((now - anchorMs) * 20 * speed / 1000) - (tick - anchorTick)`, capped at `MAX_CATCH_UP = 8`. When the cap is hit, or the speed changes, it re-anchors to `now`. So a stall (a background tab, a GC pause) slows the game down instead of making it fast-forward. Speeds are the type `Speed = 0.5 | 1 | 2 | 4`.
- **The loop:** after `init`, the worker runs `due` ticks, posts one snapshot of the last tick, and sets a `setTimeout` for the next due tick. If several ticks ran in one wake, only the last snapshot is sent. Its `prev_pos` is from the tick just before, so interpolation still works.
- **Measuring:** the worker times each `step()` with `performance.now()` (the worker is the host, not the sim, so wall-clock time is allowed here) and sends the mean step time with each snapshot.
- Tests (Vitest, fake time): 1x runs 20 ticks per second, 4x runs 80, 0.5x runs 10; a speed change doesn't jump the tick count; a 5-second stall runs at most 8 ticks and then continues at the normal rate.

## Step 7: Bridge and protocol

```ts
// protocol.ts
type ToWorker =
  | { kind: 'init'; setup: Setup; seed: bigint }
  | { kind: 'setSpeed'; speed: Speed };

type FromWorker =
  | { kind: 'ready'; status: SimStatus; layout: SnapshotLayout; bounds: Bounds }
  | { kind: 'snapshot'; buffer: ArrayBuffer; speed: Speed; tickMs: number; stepMs: number }
  | { kind: 'error'; message: string };
```

- `SimClient` becomes `start(setup, seed)`, `setSpeed(speed)`, `onMessage(listener)`, `dispose()`. `WorkerSimClient` decodes `snapshot` messages before emitting them, so the rest of the client only sees decoded snapshots. `FakeSimClient` records `setSpeed` calls and emits hand-built snapshots.
- **`bridge/snapshot.ts`:** `decodeSnapshot(buffer, layout): Snapshot`, where `Snapshot = { tick, agentCount, floats: Float32Array, styles: Uint32Array, stride }`. Both views share the transferred buffer, so nothing is copied. It throws on a version mismatch. Tests: decode a buffer built in the test; a wrong version throws.
- The setup JSON is imported in `app/start.ts` from `content/debug/wander.json`. Vite needs `server.fs.allow` for the repo root and `resolveJsonModule` in `tsconfig.json`. The import is typed with the generated `Setup` type.

## Step 8: Rendering

```
client/src/render/
  Renderer.ts          owns the Pixi app; fits bounds to the window; per frame: agentLayer.update(alpha)
  AgentLayer.ts        ParticleContainer with one Particle per agent
  interpolate.ts       pure: lerp positions from a Snapshot at alpha into an output array
  interpolate.test.ts
```

- **`AgentLayer`:** a v8 `ParticleContainer` with `dynamicProperties: { position: true, color: true }`, and a 3 px dot texture made once with `Graphics` + `generateTexture`. When the agent count changes it adds or removes particles, so the pool always matches the snapshot. Tint by side: two colors that read well on the dark ground (final palette in M12).
- **Interpolation:** `Renderer.setSnapshot(s)` records `receivedAt = performance.now()`. Each frame, `alpha = clamp((now - receivedAt) / tickMs, 0, 1)`, and each dot is drawn at `lerp(prev, pos, alpha)`. The picture runs one tick (50 ms at 1x) behind the sim, which is invisible, and motion stays smooth at any frame rate.
- **Fit to window:** a `world` container scaled so the bounds fill the window with a small margin, recomputed on resize.
- `Renderer.fps()` reads the Pixi ticker, so the app can show it.
- Tests: `interpolate` at alpha 0, 0.5 and 1; Pixi itself is checked by the e2e test and by eye.

## Step 9: View-model store and UI

- **Store:**
  ```ts
  type SimView =
    | { kind: 'loading' }
    | { kind: 'running'; tick: number; agentCount: number; speed: Speed; stepMs: number }
    | { kind: 'failed'; message: string };
  // plus: fps: number
  ```
  `speed` comes from the worker's snapshot messages, so the UI shows the speed the sim actually runs at, not the last button pressed.
- **`app/connectSim.ts`** sends each snapshot to the renderer and writes the store's `running` view. `app/start.ts` copies `renderer.fps()` into the store twice a second.
- **`ui/SpeedControl.tsx`:** four buttons, `0.5x 1x 2x 4x`, with `aria-pressed` on the current one. The UI doesn't import the bridge. It gets `onSpeed: (s: Speed) => void` as a prop, which `app/start.ts` wires to `sim.setSpeed` (code rule 7: the UI never changes game state; speed isn't game state, but the same one-way wiring keeps it testable).
- **`ui/SimStatusBadge.tsx`:** `tick 1234 · 3000 agents · 60 fps · step 0.4 ms` (`data-testid="sim-status"`). It stays a debug readout; the real HUD comes in M6/M9.
- Tests: `connectSim` turns a fake snapshot into the `running` view; clicking `4x` calls `onSpeed(4)`; the badge shows the failed state.

## Step 10: Determinism and e2e tests

- **`scripts/determinism.mjs`:** both sides load `content/debug/wander.json`, seed 42, 3,000 agents, 1,000 ticks. Compare the tick-0 hash first ("setup differs"), then tick by tick, reporting the first diverging tick. It also prints the mean and worst WASM step time, and warns (without failing) above the 12 ms budget. M11 makes the budget a hard check, against realistic combat load.
- **e2e (`expectGameScreen`):**
  - the badge shows `3000 agents` and a tick that keeps increasing;
  - measure the tick rate over 1 second at 1x, click `4x`, and measure again: the rate is at least 2.5× higher (loose, so headless timers don't make it flaky), and `4x` is `aria-pressed`;
  - the battlefield canvas is visible, and no page errors.

  The same checks run in the web and Electron projects. FPS is not asserted in e2e, because headless rendering says nothing about real frame rate. It's checked by hand (Verification step 4).

---

## Order of work

1. Step 1–2: `core/` with tests. Nothing visible yet, but each block is done.
2. Step 3–4: world, systems, pipeline, snapshot; `cargo test` green.
3. Step 5: wasm and harness; extend `determinism.mjs`. **This is the riskiest step; do it before any client work.** If native and WASM diverge, find out now, with three thousand agents and two systems, not in M4.
4. Step 5 bench: record the baseline numbers in this file's status section.
5. Steps 6–9: client.
6. Step 10, then `npm run check`.
7. Fill in this plan's status section (what differs from the plan, bench numbers), and update CLAUDE.md if a command or rule changed.

## Risks

| Risk | Mitigation |
|---|---|
| f32 results differ between native and WASM | Only IEEE-exact ops and `libm`; clippy bans the rest; determinism test with the real load at step 3 of the order of work |
| Setup parses to different floats on the two sides | `float_roundtrip`; tick-0 hash compared first |
| NaN bit patterns break the hash | Canonicalize NaN in `Fnv1a::f32`; `debug_assert!` finite positions |
| Snapshot layout drifts between Rust and TS | Layout sent from wasm at runtime; version field in the header; golden byte test |
| Timer jitter makes motion stutter | Interpolate by time since the last snapshot; one tick of render delay hides jitter |
| Background tab or GC stall causes a burst of ticks | `MAX_CATCH_UP`, then re-anchor: the game slows instead of fast-forwarding |

---

## Files created or changed (representative)

**Rust:** `Cargo.toml` (lint), `crates/sim/Cargo.toml`, `crates/sim/clippy.toml`, `crates/sim/src/{lib,setup,world,pipeline,testing,forces,behavior,movement,output}.rs`, `crates/sim/src/core.rs` (renamed from `core/mod.rs`), `crates/sim/src/core/{math,rng,ids,events,grid,spatial}.rs` (new) and `{clock,hash}.rs` (extended), `crates/sim/src/behavior/wander.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/main.rs`.

**Content:** `content/debug/wander.json`.

**Client:** `client/src/bridge/{protocol,SimClient,WorkerSimClient,FakeSimClient,snapshot}.ts`, `client/src/worker/{sim.worker,tickSchedule}.ts`, `client/src/render/{Renderer,AgentLayer,interpolate}.ts`, `client/src/state/store.ts`, `client/src/ui/{App,SpeedControl,SimStatusBadge}.tsx`, `client/src/app/{start,connectSim}.ts`, `client/vite.config.ts`, `client/tsconfig.json`, plus tests next to each.

**Scripts and tests:** `scripts/determinism.mjs`, `e2e/expectGameScreen.ts`.

## Verification

1. `cargo test --workspace`: unit and proptest tests pass, including the PCG reference vectors and the spatial-hash-vs-brute-force property.
2. `cargo bench`: tick time at 3,000 and 10,000 agents is recorded here; 3,000 is under 5 ms native.
3. `npm run test:determinism`: 1,001 of 1,001 hashes match (tick 0 plus 1,000 ticks) with 3,000 agents, and the WASM step time is printed.
4. `npm run dev`, then open the URL: 3,000 dots in two colors wander smoothly, and the badge shows about 60 fps. DevTools' performance panel shows no long frames on the main thread.
5. Click each speed: the badge's tick rate follows (10, 20, 40, 80 ticks/s), and the motion stays smooth at 0.5x (interpolation working) and at 4x.
6. Switch to another tab for 10 seconds and back: the dots continue from where they were, without a burst of fast motion.
7. Put `f32::sin` or `mul_add` into a system: `npm run lint` fails. Revert.
8. `npm run check` passes.
