# ZeroLine

A top-down defense strategy game. The player prepares a defense on a budget, then watches thousands of soldiers (drawn as dots) fight it out and intervenes with scarce abilities. It runs in the browser and as an Electron desktop app.

A deterministic Rust simulation, compiled to WebAssembly and run in a Web Worker, does all the game logic. A TypeScript client draws it with PixiJS and shows the UI with React.

**Rules for working in this repo** (code rules, determinism, commands, test groups): [CLAUDE.md](CLAUDE.md). Read it before changing code.

## Status

A vertical slice, built milestone by milestone ([docs/implementation-plan.md](docs/implementation-plan.md)):

- **Built (M0–M13, M15, M16):** the sim core, vector maps, movement, vision and combat, squad behavior and morale, prep and player orders, territory and momentum, two enemy doctrines (*Steamroller*, *Recon in force*), abilities, objectives and score, menus and mission flow, the map editor, unit looks and map symbols, sound, the tutorial, two large maps from OpenStreetMap, abilities that come from buildings on the map (artillery gun, drone station, air control post), and the mortar team and AT gun.
- **Next:** M14, playtests on all three maps and fixing what they find.

What's playable:

| Map | Missions |
|---|---|
| *River town* (small; three bridges and a ford) | Tutorial, *Hold the line*, *Delay and demolish* |
| *Hochdorf* (large, from OSM) | *Hold Hochdorf* |
| *Linthal* (large, from OSM; two fronts) | *Hold Linthal* |
| *Practice field* (made in the editor) | *Hold the farm* |

[docs/architecture.md](docs/architecture.md) describes the target design. Mission modifiers (`content/modifiers.rs`) aren't built yet. The code is the source of truth for what is built.

## Getting started

Needs Node ≥ 22.12 and Rust (the version in `rust-toolchain.toml`, with the wasm32 target). The WASM build also needs `wasm-bindgen-cli` at the version in `Cargo.lock`; `npm run build:wasm` prints the exact install command if it's missing.

```
npm install
npm run dev              # builds sim.wasm, starts the client at http://localhost:5173
npm run dev:desktop      # Electron against the dev server
npm run editor           # the map editor (reads and writes maps-src/)
npm run test:fast        # the tests to run after every change (~10 s)
npm run lint             # eslint, dependency rules, clippy, rustfmt
```

The full command list, the slower test groups and how to run headless battles with `harness` are in [CLAUDE.md](CLAUDE.md#commands).

## Working together

`main` is protected: changes reach it only through a pull request, and a pull request needs an approval from the repo owner before it can be merged.

1. Branch from an up-to-date `main`: `git switch main && git pull && git switch -c <short-topic>`.
2. Commit, then push the branch: `git push -u origin <short-topic>`.
3. Open a pull request. Say what changed and which test groups it needs (see the table under *Test groups* in [CLAUDE.md](CLAUDE.md#test-groups)).
4. Before asking for review: `npm run test:fast` and `npm run lint` pass. A change to the sim, the tick or `sim-wasm` names the slower groups it touches (`test:slow`, `test:river`, `test:determinism`, …) so the reviewer can run them.
5. After approval the pull request is merged into `main`. New commits after an approval need a new one.

Keep a pull request to one topic. A milestone-sized change gets a plan in `docs/plans/` first.

## Documents

| File | Read it for |
|---|---|
| [CLAUDE.md](CLAUDE.md) | Code rules, determinism rules, commands, test groups. Short version of the architecture |
| [docs/architecture.md](docs/architecture.md) | The full architecture: tick pipeline, stores and events, state modeling, sim ↔ client boundary, testing. Read it before structural changes |
| [docs/design-research.md](docs/design-research.md) | Game design: what the game is and why |
| [docs/implementation-plan.md](docs/implementation-plan.md) | Milestones of the slice, what "done" means for each, and their status |
| [docs/plans/m*.md](docs/plans/) | One detailed plan per milestone, with the decisions made while building it |
| [docs/ideas.md](docs/ideas.md), [docs/implemented-ideas.md](docs/implemented-ideas.md) | Ideas for after the slice, and the ones already built |
| [docs/performance/](docs/performance/) | Tick costs on the large maps and options to speed it up |
| [content/README.md](content/README.md) | Every content file and field, its range, and the game rules it drives |
| [maps-src/README.md](maps-src/README.md) | The map source format, how to build and preview a map, and what gets checked |
| [tools/osm-map/README.md](tools/osm-map/README.md) | Making a map from OpenStreetMap |
| [tools/sounds/README.md](tools/sounds/README.md) | The game's sounds: where they come from and how to add one |

## How it fits together

```
content/*.json ─┐
content/maps/  ─┼─► crates/sim ─► crates/sim-wasm ─► client/src/worker ─► client/src/bridge ─┬─► render (PixiJS)
                │   (pure, deterministic)   (wasm-bindgen)    (Web Worker)          (SimClient)        ├─► state → ui (React)
                │                                                                                      ├─► audio
                │                                                                                      └─◄ tools (input → Command)
                └─► crates/harness (native CLI: headless battles, sweeps, hashes, maps, missions)

maps-src/*.map.json ─► crates/map-source ─┬─► content/maps/ (harness map build)
                                          └─► crates/map-wasm ─► client/src/editor (the map editor)
```

- The simulation's only input is `Command`s; its only outputs are `Snapshot`s and `PresentationEvent`s. API: `Sim::new(content, map, mission, seed)`, `step(commands)`, `catalog`, `snapshot`, `state_hash` ([crates/sim/src/lib.rs](crates/sim/src/lib.rs)).
- One tick is one function, [crates/sim/src/pipeline.rs](crates/sim/src/pipeline.rs), calling the systems in a fixed order. Read it first: it is the table of contents of the game.
- The enemy commander issues the same `Command`s as the player and sees the world through its side's fog.
- seed + content + map + mission + command log = a replay. Native and WASM builds must give the same state hash on every tick.

## Repository layout

```
Cargo.toml              Rust workspace
package.json            npm workspaces (client, desktop) and every top-level script
rust-toolchain.toml     pinned Rust version, with the wasm32 target

crates/
  sim/                  the simulation: pure, deterministic, no I/O
    src/lib.rs            Sim: the public API
    src/pipeline.rs       the tick, system by system
    src/world.rs          World: the stores, data only
    src/<module>.rs       a system's public API; its parts in src/<module>/ (no mod.rs files)
    src/tests/            scenario tests (matchups, behavior, prep, territory, commander, …)
    src/testing/          TestWorld helpers: small content and maps for unit tests
    tests/                integration tests on the shipped River town content
    benches/tick.rs       criterion benchmarks (cargo bench -p sim)
  sim-wasm/             wasm-bindgen wrapper; generates the TS types the client imports
  map-source/           vector map sources → MapDef, display list, SVG; map checks
  map-wasm/             the editor's Rust (compiler, resize, mission check), kept out of sim.wasm
  harness/              native CLI: battle, sweep, hash, profile, map, mission (src/main.rs)

client/                 Vite app (TypeScript, React, PixiJS)
  src/main.tsx            entry point of the game
  src/app/                wiring: start.ts loads content and connects sim, store, renderer, tools; menus, flow, tutorial
  src/worker/             sim.worker.ts runs sim.wasm and the tick schedule
  src/bridge/             SimClient (worker and fake), protocol, snapshot decoding
  src/render/             PixiJS layers: terrain, agents, fog, structures, zones, territory, intel, effects
  src/state/store.ts      Zustand view-model store: data and setters, no logic
  src/ui/                 React screens: menus, briefing, HUD, debrief, tutorial
  src/tools/              input tools that turn pointer input into Commands
  src/audio/              sound: the bank, mixer, firefight and positional sound
  src/editor/             the map editor (client/editor.html); the game never imports it
  src/generated/          sim.wasm and its TS types (git-ignored; npm run build:wasm)
  .dependency-cruiser.cjs enforces the import rules between these folders

desktop/                Electron shell (src/main.ts)
content/                game data as JSON, validated at load (see content/README.md)
  maps/                   maps built from maps-src/ (grids, look, picture); don't edit by hand
  missions/               playable missions, their example defenses and command logs; missions/<map>/ for editor maps
  debug/                  debug and test battles
  sounds/                 the game's sounds (credits in sounds/CREDITS.md)
maps-src/               map sources (.map.json)
tools/osm-map/          maps from OpenStreetMap (Python)
tools/sounds/           generating and cutting the sounds (Python)
scripts/                build-wasm, determinism (native vs. WASM hash check), perf, start/stop scripts
e2e/                    Playwright smoke tests for the web build, the editor and Electron
.claude/skills/         map-design and mission-design walkthroughs
```

### Simulation modules (`crates/sim/src/`)

| Module | What it owns |
|---|---|
| `core` | Building blocks without game rules: ids, `math` (the only place trig is called, via `libm`), seeded `rng`, `grid`, `spatial` hash, `events` queues, `clock` |
| `content` | Definitions loaded from JSON, validated, read-only afterwards; the `Catalog` the client reads |
| `map` | Terrain grid, sectors, destructibles (bridges, buildings), structures, building and demolishing, map validation |
| `setup` | Turning a mission into the starting world: placed squads, territory, the attack |
| `mission` | The phase (prep → assault → resolved) and the attacker's waves |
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
| `construction` | Engineers building during the assault |
| `demolition` | Wiring bridges to blow them |
| `abilities` | Strikes in flight, the assets that cast them, their ammo and reload, and their effects |
| `ai` | The enemy commander: `Doctrine`, its fog-filtered view, target scoring, *Steamroller* and *Recon in force* |
| `objectives` | The mission's win and loss rules |
| `record` | The record of the battle: counts and dated moments, for the score and the debrief |
| `score` | The score of a win and the tier it reaches |
| `output` | Snapshots, presentation events, the state hash |

## Where to start for common changes

| Change | Start here |
|---|---|
| Tune a unit, weapon or rule | `content/*.json` and [content/README.md](content/README.md). No code. Measure it with `harness battle` / `harness sweep` |
| Add a simulation system | A new module in `crates/sim/src/`, one line in `pipeline.rs`, unit tests with a `TestWorld` |
| Add a player action | A `Command` in `crates/sim/src/orders/command.rs`, its handling in `orders`, then a tool in `client/src/tools/` |
| Show something new on the battlefield | A layer in `client/src/render/`, fed from the snapshot |
| Show something new in the UI | The view-model in `client/src/state/store.ts`, a component in `client/src/ui/` |
| Make or change a map | `npm run editor`, or the source in `maps-src/` (see [maps-src/README.md](maps-src/README.md)), then `npm run build:maps` |
| Make or change a mission | `content/missions/<map>/<id>.json` with `harness mission new / check / describe` |
| Fix a bug found in play | Record its command log and make it a replay test |

## Credits

- The map style (`content/map-style.json`) follows the colours and layer order of [MapTiler Basic GL style](https://github.com/openmaptiles/maptiler-basic-gl-style): code BSD-3-Clause, design CC BY 4.0, © MapTiler, © OpenMapTiles contributors.
- Hochdorf and Linthal are drawn from [OpenStreetMap](https://www.openstreetmap.org/copyright) data, © OpenStreetMap contributors, available under the Open Database License.
- Map labels are set in [Noto Sans](https://notofonts.github.io/) (`content/fonts/`, SIL Open Font License 1.1, see `content/fonts/OFL.txt`).
- Music and sound effects: see [content/sounds/CREDITS.md](content/sounds/CREDITS.md).
