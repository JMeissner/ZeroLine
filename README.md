# ZeroLine

A top-down defense strategy game. The player prepares a defense on a budget, then watches thousands of soldiers (drawn as dots) fight it out and intervenes with scarce abilities. It runs in the browser and as an Electron desktop app.

A deterministic Rust simulation, compiled to WebAssembly and run in a Web Worker, does all the game logic. A TypeScript client draws it with PixiJS and shows the UI with React.

**Rules for working in this repo** (code rules, determinism, commands): [CLAUDE.md](CLAUDE.md). Read it before changing code.

## Status

A vertical slice on one map, *River town*, built milestone by milestone ([docs/implementation-plan.md](docs/implementation-plan.md)):

- **Built (M0–M8):** skeleton, sim core, map import, movement, vision and combat, squad behavior and morale, prep phase and player orders, territory and momentum, and the enemy commander (*Steamroller*).
- **Next:** M9 abilities and command points ([docs/plans/m9-abilities.md](docs/plans/m9-abilities.md)), then objectives and score, slice content and balance, playtest.

[docs/architecture.md](docs/architecture.md) describes the target design. Some modules it lists (`abilities/`, `objectives/`, `content/modifiers.rs`) don't exist yet. The code is the source of truth for what is built.

## Documents

| File | Read it for |
|---|---|
| [CLAUDE.md](CLAUDE.md) | Code rules, determinism rules, commands. Short version of the architecture |
| [docs/architecture.md](docs/architecture.md) | The full architecture: tick pipeline, stores and events, state modeling, sim ↔ client boundary, testing. Read it before structural changes |
| [docs/design-research.md](docs/design-research.md) | Game design: what the game is and why |
| [docs/implementation-plan.md](docs/implementation-plan.md) | Milestones of the slice and what "done" means for each |
| [docs/plans/m*.md](docs/plans/) | One detailed plan per milestone, with the decisions made while building it |
| [content/README.md](content/README.md) | Every content file and field, its range, and the game rules it drives |
| [maps-src/README.md](maps-src/README.md) | The map source format, how to build and preview a map, and what gets checked |

## How it fits together

```
content/*.json ─┐
content/maps/  ─┼─► crates/sim ─► crates/sim-wasm ─► client/src/worker ─► client/src/bridge ─┬─► render (PixiJS)
                │   (pure, deterministic)   (wasm-bindgen)    (Web Worker)          (SimClient)        ├─► state → ui (React)
                │                                                                                      └─◄ tools (input → Command)
                └─► crates/harness (native CLI: headless battles, hashes, map import)
```

- The simulation's only input is `Command`s; its only outputs are `Snapshot`s and `PresentationEvent`s. API: `Sim::new(content, map, mission, seed)`, `step(commands)`, `catalog`, `snapshot`, `state_hash` ([crates/sim/src/lib.rs](crates/sim/src/lib.rs)).
- One tick is one function, [crates/sim/src/pipeline.rs](crates/sim/src/pipeline.rs), calling the systems in a fixed order. Read it first: it is the table of contents of the game.
- The enemy commander issues the same `Command`s as the player and sees the world through its side's fog.
- seed + content + map + mission + command log = a replay. Native and WASM builds must give the same state hash on every tick.

## Repository layout

```
Cargo.toml              Rust workspace (sim, sim-wasm, harness)
package.json            npm workspaces (client, desktop) and every top-level script
rust-toolchain.toml     pinned Rust version, with the wasm32 target

crates/
  sim/                  the simulation: pure, deterministic, no I/O
    src/lib.rs            Sim: the public API
    src/pipeline.rs       the tick, system by system
    src/world.rs          World: the stores, data only
    src/<module>.rs       a system's public API; its parts in src/<module>/ (no mod.rs files)
    src/tests/            scenario tests (matchups, behavior, prep, territory, commander)
    src/testing/          TestWorld helpers: small content and maps for unit tests
    tests/                integration tests on the shipped River town content
    benches/tick.rs       criterion benchmarks (cargo bench -p sim)
  sim-wasm/             wasm-bindgen wrapper; generates the TS types the client imports
  map-source/           vector map sources → MapDef, display list, SVG
  harness/              native CLI: battle, hash, map (src/main.rs lists the subcommands)

client/                 Vite app (TypeScript, React, PixiJS)
  src/main.tsx            entry point
  src/app/                wiring: start.ts loads content and connects sim, store, renderer, tools
  src/worker/             sim.worker.ts runs sim.wasm and the tick schedule
  src/bridge/             SimClient (worker and fake), protocol, snapshot decoding
  src/render/             PixiJS layers: terrain, agents, fog, structures, zones, territory, intel, effects
  src/state/store.ts      Zustand view-model store: data and setters, no logic
  src/ui/                 React panels: prep, assault bar, radio line, speed, debug
  src/tools/              input tools that turn pointer input into Commands
  src/generated/          sim.wasm and its TS types (git-ignored; npm run build:wasm)
  .dependency-cruiser.cjs enforces the import rules between these folders

desktop/                Electron shell (src/main.ts)
content/                game data as JSON, validated at load (see content/README.md)
  maps/                   maps built from maps-src/ (grids, look, picture); don't edit by hand
  missions/               playable missions and their scripted defenses (command logs)
  debug/                  debug and test battles
maps-src/               map sources (.map.json)
scripts/                build-wasm.mjs, determinism.mjs (native vs. WASM hash check)
e2e/                    Playwright smoke tests for the web and Electron builds
```

### Simulation modules (`crates/sim/src/`)

| Module | What it owns |
|---|---|
| `core` | Building blocks without game rules: ids, `math` (the only place trig is called, via `libm`), seeded `rng`, `grid`, `spatial` hash, `events` queues, `clock` |
| `content` | Definitions loaded from JSON, validated, read-only afterwards; the `Catalog` the client reads |
| `map` | Terrain grid, sectors, destructibles (bridges, buildings), structures, building and demolishing, map validation |
| `setup` | Turning a mission into the starting world: placed squads, territory, the attack |
| `mission` | Phase (prep → assault) and the attacker's waves |
| `orders` | Validating and applying `Command`s (phase rules, budget, ownership) |
| `zones` | The zones the player draws and the squads that hold them |
| `economy` | The prep budget |
| `forces` | Agents, squads and rosters: spawn, deploy, damage, despawn |
| `vision` | Line of sight on the grid, fog per side |
| `behavior` | The squad state machine and each soldier's stance, cover and steering |
| `movement` | Flow fields per movement class, moving agents |
| `combat` | Targets, hit chance, fire, blasts, mines |
| `morale` | Morale losses and recovery, breaking, cascades |
| `territory` | Sector control, presence, supply, momentum |
| `ai` | The enemy commander: `Doctrine`, its fog-filtered view, target scoring, *Steamroller* |
| `output` | Snapshots, presentation events, the state hash |

## Getting started

Needs Node ≥ 22.12 and Rust (the version in `rust-toolchain.toml`, with `wasm-bindgen-cli` at the version in `Cargo.lock`).

```
npm install
npm run dev              # builds sim.wasm, starts the client at http://localhost:5173
npm run dev:desktop      # Electron against the dev server
npm run test:fast        # the tests to run after every change (~10 s)
npm run check            # everything: build, maps, lint, Rust and client tests, determinism, e2e
```

The full command list, and how to run headless battles with `harness`, is in [CLAUDE.md](CLAUDE.md#commands).

## Where to start for common changes

| Change | Start here |
|---|---|
| Tune a unit, weapon or rule | `content/*.json` and [content/README.md](content/README.md). No code |
| Add a simulation system | A new module in `crates/sim/src/`, one line in `pipeline.rs`, unit tests with a `TestWorld` |
| Add a player action | A `Command` in `crates/sim/src/orders/command.rs`, its handling in `orders`, then a tool in `client/src/tools/` |
| Show something new on the battlefield | A layer in `client/src/render/`, fed from the snapshot |
| Show something new in the UI | The view-model in `client/src/state/store.ts`, a component in `client/src/ui/` |
| Change the map | `maps-src/river-town.map.json` (see `maps-src/README.md`), then `npm run build:maps` |
| Fix a bug found in play | Record its command log and make it a replay test |

## Credits

- The map style (`content/map-style.json`) follows the colours and layer order of [MapTiler Basic GL style](https://github.com/openmaptiles/maptiler-basic-gl-style): code BSD-3-Clause, design CC BY 4.0, © MapTiler, © OpenMapTiles contributors.
- Map labels are set in [Noto Sans](https://notofonts.github.io/) (`content/fonts/`, SIL Open Font License 1.1, see `content/fonts/OFL.txt`).
