# ZeroLine

A top-down defense strategy game: prepare a defense, watch thousands of dots fight it out, intervene with scarce abilities. Runs in the browser and on desktop.

- Design: [docs/design-research.md](docs/design-research.md)
- Architecture (full version, read before structural changes): [docs/architecture.md](docs/architecture.md)
- Plan: [docs/implementation-plan.md](docs/implementation-plan.md)

## Stack

Rust simulation core → WebAssembly (in a Web Worker) · TypeScript + Vite · PixiJS v8 (battlefield) · React + Zustand (UI) · Electron (desktop) · JSON content · vector maps (`maps-src/*.map.json`).

## Layout

```
crates/sim/        pure deterministic simulation (no I/O, no time, no rendering)
crates/map-source/ vector map sources (maps-src/*.map.json) → MapDef: curves, rasterization, checks
crates/sim-wasm/   thin wasm-bindgen wrapper + generated TS types (tsify)
crates/map-wasm/   the editor's Rust: compiler, bridges, resize, mission check and starter, views (wasm-bindgen), kept out of the game's sim.wasm
crates/harness/    native CLI: headless battles, replays, sweeps, benches, maps
client/src/        app, bridge, worker, render, tools, state, ui, audio, events, content
client/src/editor/ the map editor (client/editor.html): doc, tools, canvas, ui; the game never imports it
desktop/           Electron shell
content/           JSON definitions (units, structures, abilities, modifiers, maps, missions); missions/<map>/<id>.json for editor maps; sounds.json + sounds/*.ogg
maps-src/          map sources (.map.json); build with `harness map build`; templates/ (tracing images) is git-ignored
tools/osm-map/     maps from OpenStreetMap (Python): the generator, its hand files, README
tools/sounds/      the placeholder sounds (Python, numpy + scipy + soundfile): generate.py, README
```

Dependencies point one way: `content → sim → sim-wasm → client/bridge → render | ui | tools | audio`, wired by `client/src/app`. `render`, `ui`, `tools` and `audio` never import each other.

## Architecture essentials

- **The simulation's only input is `Command`s; its only outputs are `Snapshot`s and `PresentationEvent`s.** The public API is `Sim::new(content, map, mission, seed)`, `step(commands) -> TickOutput`, `catalog`, `snapshot`, `state_hash`.
- **The tick is `crates/sim/src/pipeline.rs`:** one function calling the systems in a fixed order. A new system is a new module plus one line there.
- **`World` is data only.** Systems are free functions that take only the stores they need, never `&mut World`.
- **One writer per piece of state.** Other modules request changes through typed events (`EventQueue<Hit>`, …), cleared every tick.
- **The AI issues the same `Command`s as the player,** via `trait Doctrine`, and sees only a read-only, fog-filtered `CommanderView`.
- **Abilities are data:** compositions of effect primitives (`Delay`, `Impact`, `Smoke`, …). Mission modifiers are pure functions over definitions, applied at load.
- **Client:** snapshot → Zustand view-model store → React UI, and snapshot → PixiJS layers. Input → `Tool` → `Command`. React and PixiJS don't share a component tree.

## Code rules

1. No `bool` or `Option` field that encodes "which state am I in". Use an `enum` with data (Rust) or a discriminated union (TS).
2. Don't store what you can derive (pinned, routing, in range). Store the fact (`suppression: f32`) and derive the status with a method.
3. Temporary conditions are entities with a lifetime (`Effect { kind, area, ends_at }`), not flags with timers.
4. No `if mission == …` / `if modifier == …` in systems. Change data at load time.
5. Systems never take `&mut World`.
6. No logic in `world.rs` or in the view-model store. Logic lives in systems and tools.
7. The UI never changes game state. It sends `Command`s.
8. Add a trait or interface only when there are two real implementations (test fakes count).
9. Name things after the game (`Squad`, `Sector`, `suppression`), not the pattern (`Manager`, `Handler`, `Data`).
10. Keep modules small. Split a file at around 400 lines.

## Determinism (simulation only)

- `Scalar = f32`. Call trig, `exp` and similar functions only through `core/math.rs` (which uses `libm`).
- Randomness only from `World.rng` (seeded PCG). Time only as `Tick`. No threads or I/O.
- No `HashMap`/`HashSet` iteration. Use `Vec`, `slotmap`, `BTreeMap` or `IndexMap`.
- seed + mission + command log = replay. A bug found in play becomes a replay test.

## Commands

```
npm run build:wasm         build sim.wasm + TS types
npm run dev                client dev server
npm run editor             the map editor (client/editor.html; reads and writes maps-src/)
npm run lint               eslint + dependency-cruiser + cargo clippy
npm test                   Vitest (client)
cargo test                 Rust unit, invariant and scenario tests
npm run test:fast          every change: Rust and client tests minus the two groups below (~10 s warm)
npm run test:slow          battles over many seeds on test maps (~1.5 min)
npm run test:river         River town's map, missions and placements (~2 min)
npm run test:determinism   native vs. WASM state-hash comparison
npm run test:e2e           Playwright smoke test
npm run build:maps         maps-src/*.map.json → content/maps/*.json, .drawing.json, .svg (harness map build)
npm run check:maps         fail if content/maps is out of date with maps-src (or holds a map whose source is gone)
npm run check:missions     every mission checked (harness mission check --all) and its schema up to date
npm run check              all of the above (the user runs it; see Test groups)
npm run test:balance       River town's balance targets (minutes; not part of check)
cargo bench                tick performance (budget: ≤ 12 ms per tick in WASM at 3,000 agents)
npm run perf -- <mission> --defense <file>   a whole mission's tick in WASM, per minute (scripts/perf.mjs)
```

`harness profile` (built with `--features profile`) takes `battle`'s arguments, plays the first seed, and times each system of the tick: the totals, a line per window, and the worst ticks with their three costliest systems. Results and causes for the large maps are in `docs/performance/`:

```
cargo run -p harness --release --features profile -- profile --content content   --mission content/missions/hochdorf/hold.json --defense content/missions/hochdorf/hold.example.json --seeds 42..42
```

### Test groups

**Run only `test:fast` (plus `lint` if needed).** Don't run `check`, `test:slow`, `test:river`, `test:e2e` or `test:balance` by yourself: they take minutes. Run one of the groups below only when it is absolutely necessary, meaning the change can't be verified any other way (for example a change to the tick's order needs `test:determinism`). Otherwise name the group in your summary and let the user run it.

| You changed | The group that covers it |
|---|---|
| Combat, behavior, morale, movement, territory, the AI or abilities (code or `content/*.json` tuning) | `test:slow`, `test:river` |
| River town: `maps-src/river-town.map.json`, `content/maps/river-town.*`, `content/missions/river-town*`, `content/debug/river-*` | `test:river`, `check:maps` |
| The tutorial: `content/tutorial.json`, `content/missions/river-town-tutorial*`, `client/src/app/tutorial/`, `client/src/ui/tutorial/` | `test:river`, `test:e2e` |
| Any map source, `content/map-style.json`, or `map-source` | `check:maps`, `test:river` (River town must stay clean of warnings) |
| Missions or the setup's types (`sim/src/setup*`) | `check:missions` |
| `sim-wasm`, `core/math.rs`, the rng, anything in the tick's order or the state hash | `test:determinism` |
| Client screens, input, the worker or the bridge | `test:e2e` |
| Lint-only, docs, a UI string | nothing more |

A test joins a group by where it lives:
- **slow:** put a test that runs a battle for seconds or more in a `mod slow` in its file. `test:fast` skips `::slow::`.
- **river:** a test that asserts on River town's ground, missions or exact placements goes in `crates/sim/tests/river_*.rs` or has `river_town` in its path (a `mod river_town`, or the name). On the client it's a `*.riverTown.test.ts` file.
- Client tests run in `node`. A file that renders React or uses DOM events starts with `// @vitest-environment jsdom`.
- The tutorial's river tests: `crates/sim/tests/river_tutorial.rs` (its mission gives each lesson on cue at the script's seed) and `client/src/app/tutorial/tutorial.riverTown.test.ts` (the shipped script parses and runs to its last card). The e2e test plays it at `?tutorial=fast` (test only, like `?capture`): every `watch` runs at fast-forward too.

A replay is seed + content + map + mission + command log. `harness hash` prints its state hash per tick (what `test:determinism` runs natively):

```
cargo run -p harness --release -- hash --content content --map content/maps/river-town.json \
  --mission content/debug/river-crossing.json --commands content/debug/river-crossing.commands.json \
  --seed 42 --ticks 1000
```

`harness battle` runs one mission over many seeds and prints who won (the tuning loop for combat content); `--commands` plays a command log on every seed, such as a mission's defense, and the outcome counts from the start of the assault. A mission with an objective ends when the sim decides it: each line says `won: held 600 s · Silver 1870` or `lost: West road 5:24 · breach North crossing 2:41 (massing 0:01), 2 broke, 3 destroyed` (and the wiring and blows), the summary counts wins by tier and losses by reason, and `--seconds` defaults to the objective's plus 10 (300 without one):

```
cargo run -p harness --release -- battle --content content --map content/maps/river-town.json \
  --mission content/debug/river-battle.json --seeds 1..20 --seconds 300
cargo run -p harness --release -- battle --content content --map content/maps/river-town.json \
  --mission content/missions/river-town.json --defense content/missions/river-town.example.json \
  --seeds 1..20 --ledger
```

`--defense <file>` places a `Defense` (the format of `*.example.json`) before the first tick, as the client's **Load example defense** does, and plays its `assault` commands (`[{ "at": 120, "command": … }]`, seconds after the assault starts; the game ignores them); a prep mission whose log never starts the assault is started by the harness after 30 s of prep (so a run with no defense at all measures "doing nothing"). `--ledger` adds, after the summary, one row per unit type and side (squads, soldiers, lost, broke, kills and of them armor, kills per 100 of its cost, shots, hits, squads bought in the assault, the Supplies its kills earned), per ability (casts, kills, soldiers pinned) and per structure (built, mine kills). `--set <path>=<value>` (repeatable) overrides any content or mission value before it's checked: `weapons.at_launcher.range=150`, `units.at_team.squadSize=4`, `mission.attack.waves.0.interval=90` (an array entry by its `id` or index). `harness sweep` takes `battle`'s arguments plus one `--vary <path>=<v1>,<v2>,…` and prints a row per value (wins by tier, losses by reason, median end, and with `--watch <unit id>` that unit's ledger line). Seeds run in parallel. `content/debug/river-town-axis-{north,main,forest}.json` are *Hold the line* with every wave from one entry:

```
cargo run -p harness --release -- sweep --content content --map content/maps/river-town.json \
  --mission content/missions/river-town.json --defense content/missions/river-town.example.json \
  --vary weapons.at_launcher.range=110,130,150 --watch at_team
```

Missions for maps made in the editor live in `content/missions/<map>/<id>.json`; `battle` and `sweep` then find the map from the folder (`--map` can go). `harness mission new <map> <id>` writes the starter for a built map, `mission check <file> | --all` lists every problem by field with a hint, `mission describe <file>` puts it in words (waves, soldiers, arrivals, budget, tiers), `mission schema` writes `content/missions/mission.schema.json`. `harness map resize <file> --left 50 --top -20 …` grows or crops a map (meters; the editor's Resize… also moves its tracing images and missions). The skills `.claude/skills/map-design` and `.claude/skills/mission-design` walk through both.

`--respond <file>` plays a defense that reads the enemy commander's reports (on each `Massing`, its reserve squads go to the named sector's zone); `--explain` prints the candidates' scores whenever the commander picks a new target; a respond file with `"barrage": "<ability id>"` also casts it at each `Massing`'s staging point (a line ability such as `air_strike` from there toward the named sector), and one with `"blow": "wired"` blows each bridge as soon as the defender has wired it (`river-town-bridges.respond.json`); `--without-abilities <side>` drops a side's abilities from the mission. Each line ends with the strikes per side (`strikes D 4 / A 5`), the reports as a timeline (`M Old town 0s · A 120s · R 190s …`) and each side's Supplies, left, earned and spent (`S D 340 +820 −760 · A 432 +432 −0`):

```
cargo run -p harness --release -- battle --content content --map content/maps/river-town.json \
  --mission content/missions/river-town.json --defense content/missions/river-town.example.json \
  --respond content/missions/river-town.example.respond.json --seeds 1..20
```

A doctrine in `content/doctrines.json` is built from slots (`target`, `timing`, `method`, `push`, `support`, `traits`, `fit`; see `content/README.md`). A mission's `attack.doctrine` names one, or `attack.phases` lists them in order, each `until` a wave, time, sector or setbacks; a phase of several is a pool the commander picks from by `fit`, changing after `stint` pushes. A wave group's `or` lists other entries the commander may pick, and `attack.generate` (instead of `waves`) draws the waves from a seed. `--ai` adds, per seed, the doctrines played and why, the reports by kind and the targets, and a summary; `content/debug/river-town-endless.json` is a pool over generated waves:

```
cargo run -p harness --release -- battle --content content --map content/maps/river-town.json \
  --mission content/debug/river-town-endless.json --defense content/missions/river-town.example.json \
  --seeds 1..8 --ai
```

## Working agreements

- Tests come with the system. Each simulation system gets unit tests with a small `TestWorld`.
- Game tuning values go in `content/*.json`, not in code.
- UI text is short and written by hand.
