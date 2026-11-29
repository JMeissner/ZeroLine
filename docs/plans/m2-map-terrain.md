# M2: Map import and terrain — detailed plan

## Context

M1 is done: 3,000 dots wander at 60 FPS over an empty 400 × 300 m field, speed control works, and native and WASM produce the same state hash for 1,000 ticks ([plans/m1-sim-core.md](m1-sim-core.md)). The battlefield has no terrain, and the renderer fits a fixed rectangle into the window.

**M2 is done when** *River town* is drawn in Tiled, imported with `harness import-map`, and rendered in the browser and in Electron, with a camera that pans and zooms. A deliberately broken map gives readable importer errors that name the Tiled object and tile. `npm run check` passes, including a new check that the committed map is up to date with its Tiled source.

M2 answers a question that every later milestone depends on: **can a map be authored in a real editor, validated, and turned into the data the simulation needs (terrain grid, sectors, destructibles), with one loader and one source of truth?** It builds:

- the map file format (`MapDef`) and its validation, in `sim`
- the `map` store: base terrain, sectors with their adjacency, destructibles, and the derived ground grid
- the Tiled importer in `harness`, with errors that point back into Tiled
- a blockout of *River town* (shapes and sectors, not art)
- the client: the `Layer` interface, a terrain layer, a sector overlay, and a camera

The agents still wander, and they still ignore terrain (dots walk on water). Movement on the map is M3.

**Environment:** Tiled is not installed on this machine. Step 0 installs it.

## Status: done (2026-11-29)

`npm run check` passes, and it now runs `check:maps`. Clippy, rustfmt, eslint and depcruise are clean. Rust tests: 86 in `sim`, 27 in `harness`. Vitest: 43. Determinism: 1,001/1,001 hashes match with River town and 3,000 agents, and the tick-0 hash now covers the map. The e2e test passes on web and Electron.

Tiled **1.12.2** is installed with `winget install Tiled.Tiled`. The ID `mapeditor.tiled` doesn't exist.

Measured:

| What | Result | M1 | Budget |
|---|---|---|---|
| Native tick, 3,000 agents on River town (`cargo bench`) | 0.16 ms | 0.20 ms | ≤ 5 ms |
| Native tick, 10,000 agents | 0.68 ms | 0.81 ms | — |
| Native snapshot packing, 3,000 / 10,000 | 11 µs / 38 µs | 11 µs / 39 µs | — |
| WASM tick, 3,000 agents (Node, determinism script) | 0.22 ms mean, 0.62 ms worst | 0.25 ms | ≤ 12 ms |
| `content/maps/river-town.json` | 135 KB, its own 130 KB chunk (2 KB gzipped) | — | — |

The tick got cheaper because the map is twice M1's area, so agent density and separation work halved.

Where the implementation differs from the plan below:
- **River town and the fixtures were re-saved by Tiled's own exporter, not refined in the Tiled GUI.** A throwaway script made the first version. Then `tiled --export-map json` rewrote `river-town.tmj`, `small.tmj` and `broken.tmj`, and `--export-tileset` rewrote `terrain.tsj`, so every committed file is one Tiled wrote. A second re-save is byte-identical and imports to the same bytes.
- **`SectorId` and `DestructibleId` live in `core/ids.rs`**, as that file's doc says new IDs should, not in `map/sectors.rs` and `map/destructibles.rs`.
- **`Map::bounds()` and `cell_size()` are methods** derived from the terrain grid, not stored fields.
- **There is one validation code path.** `validate(def)` is `Map::load(def)` with the result thrown away. The checks are split across `validate.rs` (size, legend, grids, sectors), `validate/placement.rs` (destructibles, entries) and `validate/reach.rs` (contiguity, reachability).
- **Bridge rules, made precise:** a bridge must be longer than it is wide (a square one has no short ends), have at least one water cell under it, and have walkable ground (not water, not a building; fords count) along the whole row or column past each short end.
- **Checks after a broken legend, grid or sector list are skipped.** A short row and `hp: 0` in the same file report only the row.
- **The importer keeps going past its own problems** so that one run reports everything:
  - When the sector layer has gaps, they're filled with a stand-in sector (`?`, "(no sector)"), and the simulation's sector checks are dropped because they would only repeat the problem.
  - An unnamed sector gets a stand-in name.
  - A destructible with a bad `hp` or `capacity` stays in with a stand-in value.
  - Duplicate names are reported by the importer with every object involved, and the simulation's "name is used twice" is dropped.
- **Entry positions are rounded to 1/8 m**, which is exact in binary, so f32 parsing gives the same value natively and in WASM.
- **`.gitattributes` pins LF line endings** for map files and importer fixtures. This repo has `core.autocrlf=true`, and CRLF checkouts would break `--check` and the golden tests, which compare bytes.
- **`BLESS=1 cargo test -p harness` rewrites the golden files** (`small.json`, `broken.txt`).
- **The importer is split into `convert.rs` plus `convert/{terrain,sectors,objects}.rs`** to keep files under ~400 lines.
- **The client loads the map with a dynamic import**, so it's its own chunk. The main chunk is 536 KB (Pixi and React), still over Vite's 500 KB warning.
- **`connectSim(client, map, setSim, battlefield)` takes the map**, and `SnapshotSink` became `Battlefield { showMap, setSnapshot }`. The renderer reports zoom changes through an `onZoom` option of `Renderer.mount`. The badge has `data-zoom` for the e2e test. Label placement is in `render/labels.ts`.
- **Unknown fields aren't rejected across the WASM boundary.** serde-wasm-bindgen reads only the fields a struct declares, so `deny_unknown_fields` works natively (importer, harness, Rust tests) but not in the worker. A missing or mistyped required field is still rejected. The same has been true for `Setup` since M1.
- **Not checked by hand:**
  - Verification 3 in the Tiled GUI. The same edit was made by script: moving North bridge off the river gives `destructibles › "North bridge" (#9): has no water under it`, and restoring the file gives "up to date".
  - Verification 6's 60 fps in a headed browser. Headless Chromium renders in software and ran at 20–30 fps.
  - Verification 7's window resizing. The resize path re-clamps the camera, which the camera tests cover.

---

## Decisions

1. **The `Sim` API after M2** is `Sim::new(&MapDef, &Setup, seed) -> Result<Sim, SetupError>`. The argument order already matches the final `Sim::new(content, map, setup, seed)` (architecture §2.4); M3 inserts `Content` in front.
   - `Setup` loses `bounds`. The bounds are the map's size (`width × cellSize`, `height × cellSize`).
   - `step`, `snapshot` and the snapshot layout don't change. Nothing in the map changes during a battle yet, so nothing about it needs to be sent per tick. The destructibles' state joins the snapshot in M3, when the first bridge can be blown.
2. **`sim` owns the format and all of its validation.** `MapDef` (the JSON in `content/maps/`) is defined in `sim/src/map/def.rs`. `sim::map::validate(&MapDef)` holds every semantic check, and `Sim::new` runs it too, so a hand-edited map file is checked as strictly as an imported one. The importer only adds the checks that are about Tiled itself (layer names, tile properties, polygons). There is one validator, not one per tool.
3. **The importer does the geometry; the simulation only sees grids.** Sector polygons are rasterized by the importer (cell center inside the polygon), so `MapDef` stores sectors as a grid of one-character keys, like the terrain. The simulation never does polygon math, and adjacency is *derived* at load from the sector grid (code rule 2). This differs from architecture §4.9 ("adjacency computed by the importer"), which gets updated.
4. **Grids are stored as rows of characters, with the legend in the file.** `"terrain": ["....~~~~....", …]` plus `"legend": [{ "symbol": "~", "terrain": "water" }, …]`. The file stays readable and diffable, a broken row is easy to find, and River town (320 × 200 cells) is about 130 KB. The legend is an array, not an object: tsify would type a Rust map as a JS `Map`, while a JSON import gives a plain object.
5. **Buildings and bridges are destructibles, not terrain tiles.** They're drawn as rectangles in the `destructibles` object layer, which is their only shape. The terrain under them is what's left when they're destroyed: water under a bridge, ground under a building (which becomes rubble). This removes "building footprint" from the terrain kinds in architecture §4.9, so a building's shape can't be drawn twice and disagree.
6. **The ground grid is derived and cached.** `Ground = Terrain(Terrain) | Bridge(DestructibleId) | Building(DestructibleId) | Rubble` is computed from the base terrain and the destructibles' state, like the spatial hash is computed from agents. In M2 it's built once at load. M3's demolition system rebuilds the affected cells and emits `MapChanged`. Movement cost, sight blocking and cover are derived from `Ground` in M3 and M4, not stored.
7. **Destructible state is an enum:** `DestructibleState::Intact { hp } | Destroyed` (code rule 1). Its writer, `map::demolish`, comes in M3 with its first caller (the debug "blow bridge" command). M2 only tests that a destroyed bridge yields water.
8. **Static stores use index IDs.** Sectors and destructibles are created at load and never removed, so `SectorId(u16)` and `DestructibleId(u16)` are plain index newtypes into a `Vec`, not slotmap keys. Generational IDs protect against reuse after removal, and these are never removed.
9. **The importer is strict.** Unknown layers, object types and properties are errors, not warnings, so a typo in Tiled can't silently drop a bridge. It reports *all* problems in one run and writes nothing if there is any.
10. **The client renders the map only after the sim accepted it.** The client imports `content/maps/river-town.json` and sends it to the worker in `init`. The renderer draws the terrain on `ready`, so it never draws a map the sim rejected. The JSON import is typed with a cast (`as MapDef`): TS widens JSON strings to `string`, so `"water"` can't be checked against the `Terrain` union at compile time. The sim's validation is the real check.
11. **The `Layer` interface arrives now,** with its second implementation (`TerrainLayer` next to `AgentLayer`, then `SectorLayer`), as the M1 plan said.
12. **The camera is view state, not game state.** It lives in `render/` with its input handling, and it never produces a `Command`. Left-click stays free for the tools in M6: pan is right- or middle-drag and the keyboard, zoom is the wheel.

---

## Step 0: Tiled

- Install Tiled (current stable, at least 1.10) with `winget install` (`mapeditor.tiled`, or the installer from mapeditor.org). Record the version here.
- Tiled settings the importer relies on, written down in `maps-src/README.md`:
  - map: orthogonal, fixed size (not infinite), tile layer format **CSV**, tile size 8 × 8 px
  - tileset: external **JSON** tileset (`.tsj`), not `.tsx`
  - View → Snapping → **Snap to Grid** when drawing destructibles
- `maps-src/terrain.tsj` + `maps-src/terrain.png`: one 8 × 8 px tile per terrain kind, flat colors close to the render palette. Each tile has a string property `terrain` (`open`, `road`, `forest`, `water`, `ford`, `hill`).

## Step 1: The map format (`sim/src/map/def.rs`)

```json
{
  "name": "River town",
  "cellSize": 2,
  "width": 320,
  "height": 200,
  "legend": [
    { "symbol": ".", "terrain": "open" },
    { "symbol": "=", "terrain": "road" },
    { "symbol": "T", "terrain": "forest" },
    { "symbol": "~", "terrain": "water" },
    { "symbol": "f", "terrain": "ford" },
    { "symbol": "^", "terrain": "hill" }
  ],
  "terrain": ["....====~~~~~~~~....", "…"],
  "sectors": [{ "key": "A", "name": "East fields" }, "…"],
  "sectorGrid": ["AAAAAAAABBBBBBBB", "…"],
  "destructibles": [
    { "kind": "bridge", "name": "North bridge", "area": { "x": 180, "y": 30, "width": 4, "height": 18 }, "hp": 400 },
    { "kind": "building", "name": "Church", "area": { "x": 40, "y": 90, "width": 8, "height": 6 }, "hp": 800, "capacity": 12 }
  ],
  "entries": [{ "name": "North road", "at": { "x": 638, "y": 52 } }]
}
```

- `Terrain`: `Open | Road | Forest | Water | Ford | Hill` (serde camelCase, Tsify → `"open" | "road" | …`).
- `area` is in **cells** (`CellRect`-like, integers). `at` is in meters (`Vec2`). `hp` is `Scalar`.
- `DestructibleDef` is internally tagged by `kind`. Check at implementation time that `deny_unknown_fields`, the tag and tsify's generated type agree; if they don't, use an untagged struct with a `kind` enum field and validate the combination.
- `entries` are the attackers' entry points. M8's doctrine picks among them; M2 needs them as the starting points for the reachability check. Rally points (M7) and objectives (M10) join the format when their systems do.
- Every type derives `Serialize`, `Deserialize` (`deny_unknown_fields`) and, behind the `ts` feature, `Tsify`.

## Step 2: Validation (`sim/src/map/validate.rs`)

`validate(&MapDef) -> Result<(), Vec<MapProblem>>`, where:

```rust
pub struct MapProblem { pub subject: MapSubject, pub problem: String }
pub enum MapSubject { Map, Cell(Cell), Sector(String), Destructible(String), Entry(String) }
```

It collects every problem instead of stopping at the first. The checks, in order (later checks are skipped if the grids themselves are broken):

| Check | Example message |
|---|---|
| size: `width`, `height` in 1–1024, `cellSize` in 0.5–10 | `map: cellSize must be between 0.5 and 10, got 0` |
| legend: one-character symbols, no symbol or terrain twice | `map: legend uses "~" twice` |
| grids: row count = `height`, every row `width` long, every symbol known | `tile (17, 4): "x" is not in the legend` |
| sectors: unique keys and names, every key used, every cell's key known | `sector "Old town": no cells` |
| sectors are contiguous (4-connected) | `sector "Mill quarter": split into 2 parts; a second part starts at tile (151, 88)` |
| destructibles: unique names, inside the map, no overlaps, `hp > 0`, `capacity > 0` | `destructible "Mill": overlaps "Mill house"` |
| a bridge has water under it and land beyond both of its short ends | `destructible "North bridge": doesn't reach land on its east end` |
| a building isn't on water or a ford | `destructible "Boathouse": 6 of its cells are water` |
| entries: unique names, inside the map, on ground you can walk on | `entry "Forest track": at tile (319, 140), which is water` |
| every sector is reachable on foot from an entry, with all bridges intact | `sector "West road": can't be reached on foot from any entry` |

"On foot" is a property of `Ground` (`Ground::walkable`: not water, not a building), so the check doesn't need content. M3's movement classes come from content and don't replace it.

`SetupError` becomes an enum: `Setup(FieldError) | Map(Vec<MapProblem>)`, where `FieldError` is M1's `{ field, problem }`. Its `Display` lists each map problem on its own line, so the worker's error message is readable as is.

Tests: one small hand-written map per check (a `TestMap` helper builds `MapDef`s from rows, see Step 3), asserting the subject and a key phrase of the message. Plus: the shipped `river-town.json` validates.

## Step 3: The map store (`sim/src/map.rs` and `map/`)

```
crates/sim/src/
  map.rs                 Map: the store; Map::load(&MapDef) -> Result<Map, Vec<MapProblem>>
  map/def.rs             MapDef and its parts: the file format (Step 1)
  map/validate.rs        MapProblem, MapSubject, validate (Step 2)
  map/rows.rs            rows of symbols ⇄ Grid<T>, with a legend
  map/terrain.rs         Terrain, Ground, derive_ground
  map/sectors.rs         SectorId, Sector, Sectors: grid, adjacency
  map/destructibles.rs   DestructibleId, Destructible, DestructibleState
```

- **`Map`:** `cell_size`, `bounds`, `terrain: Grid<Terrain>`, `sectors: Sectors`, `destructibles: Vec<Destructible>`, `entries: Vec<Entry>`, and `ground: Grid<Ground>` (derived, see Decision 6). `World` gains `map: Map`; `World.bounds` goes away and systems read `map.bounds`.
- **`Sectors`:** `list: Vec<Sector { key, name, cells: u32 }>`, `grid: Grid<SectorId>`, and `adjacency: Vec<Border { a, b, length }>` sorted by `(a, b)`. Two sectors are adjacent when their cells touch along an edge (4-neighbour), and `length` counts the touching cell pairs. Methods: `sector_at(pos)`, `neighbours(id)`. Adjacency is geometric. Whether a border can be *crossed* (a river with no bridge) is a movement question for M3's flow fields; M7 and M8 can combine the two.
- **`derive_ground(terrain, destructibles) -> Grid<Ground>`:** start from the terrain, then stamp each destructible: an intact bridge → `Bridge(id)`, an intact building → `Building(id)`, a destroyed building → `Rubble`, a destroyed bridge → nothing (the water shows through).
- Everything at load is integer work on grids (rasterizing already happened in the importer), so it's identical on native and WASM without any care.
- **`state_hash`** adds the terrain, the sector grid and each destructible's state. The tick-0 comparison then catches a map that parses differently on the two sides. The ground grid is derived, so it isn't hashed. Hashing ~64,000 cells per call costs well under a millisecond, and only the tests and the harness call it.
- **`TestMap`** (in `testing.rs`): `TestMap::rows(&["..~~..", "..~~.."]).sectors(&["AA~BBB", …]).bridge("B1", rect(2, 0, 2, 2)).entry("E", at(1.0, 1.0)).build() -> MapDef`. `TestWorld` takes a `TestMap` (default: an open 25 × 25 map of 2 m cells, one sector, one entry), so every existing test keeps a 50 × 50 m field.

Tests: rows round-trip through the legend; adjacency of a 3-sector strip; `sector_at` at cell edges and the map border; `derive_ground` with an intact and a destroyed bridge and building; `Map::load` on River town gives 8 sectors and 3 bridges.

## Step 4: The importer (`harness import-map`)

```
crates/harness/src/
  main.rs                  CLI: hash, import-map
  hash.rs                  print_hashes (moved out of main.rs)
  import_map.rs            run: read → convert → validate → write or check; summary
  import_map/tiled.rs      serde types for the subset of .tmj/.tsj we accept
  import_map/convert.rs    Tiled → MapDef: tile layer → rows; objects → defs; Tiled-level errors
  import_map/raster.rs     polygons and rectangles → cells (cell center inside)
  import_map/report.rs     ImportProblem with a Tiled location; formatting
```

**CLI:**
- `harness import-map <file.tmj | dir> [--out <file>] [--check]`. A directory imports every `.tmj` in it (not recursive). The default output is `content/maps/<file stem>.json`.
- `--check` imports in memory and compares with the file on disk, byte for byte. It fails with `content/maps/river-town.json is out of date; run npm run import:maps`.
- On success it prints a summary: `river-town: 320 × 200 cells (640 × 400 m), 8 sectors, 12 borders, 3 bridges, 9 buildings, 3 entries`.

**What it reads:**

| Tiled | Requirement | Becomes |
|---|---|---|
| map | orthogonal, not infinite, square tiles; custom properties `name` (string) and `cellSize` (float) | `name`, `cellSize`, `width`, `height` |
| tileset | external `.tsj`; each tile has a `terrain` property | the legend (fixed symbol per `Terrain`, written by the importer) |
| `terrain` | tile layer, CSV, no empty or flipped tiles | `terrain` rows |
| `sectors` | object layer; polygons or rectangles; a unique `name` each; together they cover every cell exactly once | `sectors` + `sectorGrid` (keys `A–Z`, `a–z`, `0–9` in object-ID order; at most 62) |
| `destructibles` | rectangles snapped to the grid, unrotated; object type `bridge` or `building`; properties `hp` (and `capacity` for buildings) | `destructibles` |
| `spawns` | points of type `entry` | `entries` |

Tiled 1.9+ calls the object type "class" in the editor. The importer accepts the `type` field and, if present, `class`.

**Errors point back into Tiled.** `report.rs` turns `MapProblem`s from `sim::map::validate` into Tiled locations, using the name → (layer, object ID) table it built while converting. Cells become tiles, which is what Tiled's status bar shows:

```
maps-src/broken.tmj: 5 problems
  map: tile layer "terrain" is stored as base64; set Map → Map Properties → Tile Layer Format to CSV
  sectors › "Old town" (#7) and "Mill quarter" (#9): overlap in 42 cells, first at tile (151, 88)
  sectors: 16 cells are in no sector, first at tile (0, 199)
  destructibles › "North bridge" (#14): doesn't reach land on its east end
  spawns › "Forest track" (#21): at tile (319, 140), which is water
```

Problems are sorted by layer, then object ID, then tile, so the output is stable. Nothing is written if there's any problem, and the exit code is 1.

**Output is deterministic:** `serde_json::to_string_pretty` (one row per line) plus a trailing newline, fields in struct order, sectors in object-ID order. Re-importing an unchanged map gives the same bytes, which is what `--check` relies on.

**Tests** (harness unit tests; `cargo test` runs them):
- a small valid fixture (`crates/harness/tests/maps/small.tmj`, 16 × 10 tiles, using `maps-src/terrain.tsj`) imports to a golden `small.json`
- `crates/harness/tests/maps/broken.tmj` breaks many rules at once and matches a golden `broken.txt`. This is the "deliberately broken map" from the done criterion, and it can be opened in Tiled to see each problem.
- one test per Tiled-level rule, with the `.tmj` built in the test (a `TiledFixture` builder): base64 layer, infinite map, missing layer, unknown layer, tile without `terrain`, flipped tile, rotated object, off-grid rectangle, unknown type, missing or non-numeric `hp`, duplicate name, gaps and overlaps between sectors
- `raster.rs`: a rectangle and a triangle rasterize to the expected cells; a cell center exactly on an edge belongs to exactly one of two touching polygons (half-open rule)

## Step 5: River town blockout

Draw `maps-src/river-town.tmj` at 320 × 200 tiles (640 × 400 m). Attackers come from the east; the defender holds the west bank. The first version can be generated by a throwaway script, then opened and refined in Tiled. It's only done once it has been saved by Tiled itself and still imports to the same output.

```
 N ↑   west bank (defender)                    river   east bank (attacker)
 ┌───────────────┬────────────────────────────┬──┬────────────────────────┐
 │               │ D North crossing   barn    │~~│ A East fields   TTT    │◀ North road
 │ H West road   │                 ══[North]══╪══╪════════════════════    │
 │  ═══════════  ├──────────────────────────  │~~├────────────────────    │
 │               │ E Old town  ▪▪ ▪▪ ▪        │~~│ B East suburb ▪ ▪      │
 │ G Church hill │   ═════════════[Town]══════╪══╪═══════════════════════ │◀ Main road
 │   ^^^ ▪ ^^^   │             ▪▪ ▪           │~~│                        │
 │               ├──────────────────────────  │~~├────────────────────    │
 │               │ F Mill quarter  ▪ mill     │~~│ C South woods  TTTTTT  │
 │               │                 ══[Mill]═══╪══╪═══ TTTTTTTTTTTTT       │◀ Forest track
 │               │   meadow             ford  │ff│ TTTTTTTTT              │
 └───────────────┴────────────────────────────┴──┴────────────────────────┘
```

| Sector | Bank | Character |
|---|---|---|
| A East fields | east | open fields and a forest strip on the north road: the kill zone before North bridge |
| B East suburb | east | a few houses at the Town bridge; the bridgehead |
| C South woods | east | forest down to the ford: the infiltration axis |
| D North crossing | west | farms and a barn at North bridge |
| E Old town | west | dense buildings at the Town bridge |
| F Mill quarter | west | the mill at Mill bridge and the meadow by the ford |
| G Church hill | west | a hill with the church, overlooking Old town and Mill quarter |
| H West road | west | the rear, where the road leaves town |

- River: 24–30 m wide, slightly bent. The ford: about 20 m wide, south of Mill bridge, where the woods come close to the water.
- Bridges: North (road, 8 m wide), Town (main road, 10 m), Mill (narrow, 4 m).
- About 9 buildings. Entry points on the east edge at the three roads.
- Sector borders follow roads and the river's middle, so each bank's sectors are clearly separate.

This is a blockout to test the pipeline and to give M3 something to path across. The layout gets tuned in M7 and M11; the art pass is M11.

## Step 6: `sim-wasm`, harness and the determinism test

- `SimHandle::new(map: &Ts<MapDef>, setup: &Ts<Setup>, seed)`. The map error comes through as the `SetupError` text, one problem per line.
- `harness hash --map content/maps/river-town.json --setup content/debug/wander.json --seed … --ticks …`.
- `scripts/determinism.mjs` loads the same two files. The tick-0 hash now also covers the map.
- `content/debug/wander.json` loses `bounds`. The bench (`benches/tick.rs`) uses River town too. Its area is twice M1's, so agent density halves and separation gets cheaper; record the new baseline next to M1's.
- npm scripts: `import:maps` (`cargo run -q -p harness --release -- import-map maps-src`) and `check:maps` (the same with `--check`), and `check` runs `check:maps` after the build.

## Step 7: Client: map data and the protocol

- `protocol.ts`: `init` gains `map: MapDef`. `MapDef`, `Terrain` and the other map types are re-exported from the generated types, as `Setup` is.
- `bridge/mapGrid.ts`: `decodeRows(rows, legend)` → `{ width, height, cells: Terrain[] }`, and the same for sectors. Tools will need it in M6 (placement preview), so it lives in `bridge/`, next to the snapshot decoder. Tests: decoding a 3 × 2 map; an unknown symbol throws.
- `app/start.ts` imports `content/maps/river-town.json` (cast to `MapDef`, Decision 10) and sends it with the setup. On `ready`, `connectSim` calls `renderer.showMap(map)`. The store's `running` view gains `mapName`.

## Step 8: Rendering: layers, terrain, sectors

```
client/src/render/
  Renderer.ts        owns the Pixi app and the camera; layers in draw order
  Layer.ts           interface Layer { container; update(frame); destroy() }
  TerrainLayer.ts    the terrain as one texture, plus bridges and buildings
  terrainPixels.ts   pure: decoded terrain → RGBA, one pixel per cell
  SectorLayer.ts     sector borders and names (debug look until M7's territory wash)
  edges.ts           pure: borders between cells of different value, merged into segments
  palette.ts         terrain colors: Record<Terrain, number>
  AgentLayer.ts      (exists) implements Layer
```

- **Draw order:** terrain, sectors, agents. `frame` carries the snapshot, alpha and the camera, so a layer can keep line widths and labels at a constant screen size.
- **`TerrainLayer`:** `terrainPixels` writes one RGBA pixel per cell into a `Uint8Array`. That becomes a texture with `scaleMode: 'nearest'`, shown by one sprite scaled by `cellSize`. That's 64,000 cells in one draw call and crisp at any zoom. Hills get a contour line, drawn from `edges` (hill vs. not hill). Bridges (brown-gray, over the water) and buildings (gray blocks with a darker outline) are `Graphics` rectangles from `destructibles`. The palette follows design-research §D.1: blue water, green forest, gray buildings, brown hills. `Record<Terrain, number>` makes a new terrain kind a compile error until it has a color.
- **`SectorLayer`:** thin light lines from `edges(sectorGrid)` and each sector's name at the cell nearest its centroid that lies inside it. Line width and text size stay constant on screen.
- **`edges`:** walks rows and columns once and merges runs of the same border into one segment, so River town's borders are hundreds of segments, not thousands.
- Tests: `terrainPixels` gives the palette color at the right offset; `edges` on a 2 × 2 grid and on an L-shape (merged segments, no duplicates); the label cell lies inside its sector, even for a U-shaped sector.

## Step 9: The camera

```
client/src/render/
  camera.ts          pure: Camera { center, zoom } and the math
  camera.test.ts
  cameraInput.ts     pointer, wheel and keyboard → camera; attached to the canvas
```

- **`Camera`:** `center` in meters, `zoom` in screen px per meter. Pure functions: `fit(viewport, bounds)`, `zoomAt(camera, screenPoint, factor, viewport, bounds)`, `panBy(camera, screenDelta, viewport, bounds)`, `clamp`, `worldToScreen`, `screenToWorld`.
- **Limits:** the smallest zoom shows the whole map (design-research §D.1: readable at one or two zoom levels); the largest is 12 px/m, where a 2 m cell is 24 px and a dot about 11 px. Along an axis where the map is larger than the view, the map always covers the view. Along an axis where it's smaller, the map is centered.
- **Input:**
  - wheel: zoom around the cursor (`factor = exp(-deltaY · k)`, so mouse wheels and trackpads both work)
  - right- or middle-drag: pan; the context menu is suppressed on the canvas
  - WASD and arrow keys: pan at a constant screen speed, frame-rate independent
  - `Home`: back to the fitted view
  - keys are ignored while focus is in an input element
- **Resize** keeps the center and re-clamps.
- `renderer.screenToWorld(p)` is public. M6's tools get it through `app/`, since `tools/` can't import `render/`.
- The zoom (relative to the fitted view) goes into the store through `app/` and shows in the badge, which the e2e test uses.
- Tests: `zoomAt` keeps the world point under the cursor fixed; zoom stays in its limits; panning can't push the map out of view; `screenToWorld(worldToScreen(p)) = p`; `fit` centers the map; `cameraInput` with synthetic wheel and pointer events (jsdom) changes the camera as expected.

## Step 10: UI, e2e and docs

- The badge shows `River town · tick 1234 · 3000 agents · 60 fps · step 0.4 ms · zoom 1.0x`.
- **e2e (`expectGameScreen`):** the badge names `River town` and `3000 agents`; the tick-rate check from M1 stays; a wheel-up over the canvas raises the zoom above `1.0x`; `Home` brings it back; no page errors. It runs on web and Electron.
- **Docs:**
  - architecture §4.9: sectors stored as a grid, adjacency derived at load; buildings and bridges only in `destructibles`; `spawns` holds entries for now; the `objectives` layer arrives in M10
  - CLAUDE.md: `npm run import:maps` and `check:maps` under Commands
  - the implementation plan's M2 entry links this plan

---

## Order of work

1. Step 0, then Steps 1–3: the format, validation and the store, with `TestMap`; `cargo test` green.
2. Step 4 with the small and broken fixtures. **The importer and its errors are the riskiest part:** Tiled's JSON has more variants than its docs suggest. Test against files Tiled actually wrote, not only against hand-written ones.
3. Step 5: the River town blockout, imported and committed.
4. Step 6: wasm, harness hash, determinism, bench. Run `test:determinism` before any client work.
5. Steps 7–9: client data, layers, camera.
6. Step 10, then `npm run check`.
7. Fill in this plan's status section (versions, bench numbers, differences from the plan) and update CLAUDE.md and the architecture.

## Risks

| Risk | Mitigation |
|---|---|
| Tiled writes variants the importer doesn't expect (base64, chunks, `class` vs. `type`, embedded tilesets) | Accept one documented subset and reject the rest with an error that says which Tiled setting to change; fixtures saved by Tiled itself |
| Sector polygons drawn by hand leave gaps or overlap | Rasterize by cell center with a half-open rule; report gaps and overlaps with a count and the first tile |
| The map parses differently on native and WASM | Integer grids only at load; the map in the tick-0 hash |
| Map JSON grows large and slows the client build or `postMessage` | Rows of characters (about 130 KB for River town); measure, and switch to run-length rows only if needed |
| Generated TS types and the JSON shape disagree (tagged enums, maps) | Arrays instead of maps; check the generated `MapDef` type early; the sim validates every map it gets |
| Camera input clashes with M6's tools | Left button stays unused in M2; camera only on right/middle drag, wheel and keys |
| Pixel texture looks too blocky | It's a blockout; the M11 art pass can replace `TerrainLayer` without touching the format |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,setup,world,pipeline,output,testing}.rs`, `crates/sim/src/map.rs` and `crates/sim/src/map/{def,validate,rows,terrain,sectors,destructibles}.rs` (new), `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,hash,import_map}.rs`, `crates/harness/src/import_map/{tiled,convert,raster,report}.rs` (new).

**Maps and content:** `maps-src/{README.md,terrain.tsj,terrain.png,river-town.tmj}`, `content/maps/river-town.json`, `content/debug/wander.json`, `crates/harness/tests/maps/{small.tmj,small.json,broken.tmj,broken.txt}`.

**Client:** `client/src/bridge/{protocol,mapGrid}.ts`, `client/src/worker/sim.worker.ts`, `client/src/render/{Renderer,Layer,TerrainLayer,terrainPixels,SectorLayer,edges,palette,camera,cameraInput,AgentLayer}.ts`, `client/src/state/store.ts`, `client/src/ui/SimStatusBadge.tsx`, `client/src/app/{start,connectSim}.ts`, plus tests next to each.

**Scripts, tests and docs:** `package.json`, `scripts/determinism.mjs`, `e2e/expectGameScreen.ts`, `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md`.

## Verification

1. `cargo test --workspace`: validation, store, importer and raster tests pass, including the golden `small.json` and `broken.txt`.
2. `cargo run -p harness -- import-map crates/harness/tests/maps/broken.tmj`: every problem is listed with its layer, object name, object ID and tile, and nothing is written.
3. Open `maps-src/river-town.tmj` in Tiled, move a bridge off the river, save, run `npm run import:maps`: the error names the bridge. Undo, save, re-import: `content/maps/river-town.json` is unchanged (`git diff` is empty).
4. `npm run check:maps` fails after editing the `.tmj` without re-importing, and passes after.
5. `npm run test:determinism`: all hashes match with River town and 3,000 agents.
6. `npm run dev`: River town is drawn (river, three bridges, ford, forest, hill, buildings, sector borders and names) with 3,000 dots on it at about 60 fps.
7. Wheel zooms around the cursor, right-drag and WASD pan, the map can't be dragged out of view, `Home` fits it again, and resizing the window keeps the view sensible.
8. Break `content/maps/river-town.json` by hand (a short row): the app shows the sim's error, and nothing is drawn.
9. `npm run check` passes.
