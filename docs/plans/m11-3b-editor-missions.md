# M11.3b: Map editor — templates, own maps, automatic bridges, missions, and the rest of a complete editor

## Context

M11.3a built the vector map format, the compiler (`crates/map-source`), the editor (`client/editor.html`, dev-server only) and `harness map`. It isn't yet a complete authoring tool:

1. You can't trace a map from a reference image.
2. The editor opens and overwrites any file in `maps-src/`, River town included, and opens River town by default.
3. A road drawn over a river stops at the water (`roads.over` excludes water and ford). You must draw a bridge rectangle by hand, and the TS-only "propose a bridge" click (`RectTool.bridgeOnRoad`) misses diagonal banks and treats a ford as water.
4. Missions can't be made for new maps. `MissionSetup` (`crates/sim/src/setup.rs`) names no map, and the game binds River town's missions by static imports. A new map gets only the generated Test play mission (`client/src/app/testPlay.ts`). There is also no mission check that lists every problem, no schema and no `harness mission`.
5. Missing from any real editor: Save as, rename and delete; resizing; crash safety; box select, copy and paste, rotate and scale; gameplay views; gameplay warnings; help; and e2e coverage beyond one smoke test.

## Decisions

1. **Templates are saved with the map:** a sidecar plus copied images, never read by the compiler or the game.
2. **Shipped maps are hidden in the editor:** the file server won't list, read or write them. `harness` and the source file stay open to Claude for development.
3. **Your maps and missions live in the repo beside the shipped ones:** `maps-src/<name>.map.json` and `content/missions/<map>/<id>.json`.
4. **Shared logic:** editor logic that Claude also needs lives in Rust and is exported through `crates/map-wasm`. That covers bridges, the mission starter and check, resize, and the analyses. The editor and `harness` then run the same code, as the compiler already does.

---

## Step 1: Shipped maps are protected; opening your maps

- **New `content/shipped.json`:** `{ "maps": ["river-town"] }`, the one list of maps that ship. Their missions (`content/missions/river-town*.json`) are protected with them.
- **`client/vite/mapFiles.ts`:**
  - Read the list at startup.
  - `list()` leaves shipped names out and returns `{ name, modified }`.
  - Return 403 ("ships with the game") for read and write of a shipped map, for `?new` with a shipped name, and for every map, template, mission or file-management endpoint below that names one, as source or target.
  - Drop SSE events for shipped files.
- **`client/src/editor/start.ts`:**
  - No `river-town` default. Open `?map=` if it's listed, else the most recently changed map, else the New dialog.
  - `NewMapDialog` refuses shipped names.
- **Tests:**
  - New `client/vite/mapFiles.test.ts`: the handler on a temp dir, with shipped maps hidden and 403s for read, write and `?new`.
  - e2e: River town isn't in Open, and another map opens.

## Step 2: Background templates (tracing images)

- **Storage:** `maps-src/templates/<map>/templates.json` plus the images.
  - Format: `{ "templates": [ { "id", "file", "at": [x, y], "width", "angle", "opacity", "shown", "locked" } ] }`. Units are meters, `at` is the top-left corner, and the height follows the image's aspect.
  - Git-ignored, because tracing images are often third-party and large. This is easy to flip.
- **Server endpoints:**
  - `GET`/`PUT /__maps/templates/<map>` for the sidecar, written atomically.
  - `PUT`/`GET`/`DELETE /__maps/templates/<map>/<file>` for images: png, jpeg and webp, the name checked, about 30 MB at most.
- **Store:** a `templates` slice (list, selected) in `editor/doc/store.ts`, loaded on `open()` and saved debounced. It's editor state like `hidden` and `locked`: not in the `Doc` and not in undo.
- **Canvas:**
  - A `templates` container between `base` and `overlay` in `EditorCanvas.ts`: one Sprite per template, in meters, with alpha and rotation.
  - Drawn over the ground, so map and image show through each other. Hidden in the Preview view.
  - Camera bounds grow to include shown templates, so an image larger than the map can be panned over. The map size stays its own.
- **`TemplateTool` (key `I`):**
  - Drag moves the template, and corner handles scale it with the aspect kept.
  - **Scale by two points:** click two points, type their true distance, and the image rescales about the first point.
  - Other tools ignore templates.
  - New `Effect` kind `template` in `tools/Tool.ts`, applied in `toolInput.ts`; `EditorContext.templates`.
- **UI:**
  - A Templates group in `ui/Layers.tsx` (show, lock, select, remove; remove deletes the file).
  - **Add image…**: a picker, or drop onto the canvas. The image lands centred in view at the map's width.
  - Inspector: opacity slider, width, angle, Scale by two points.
  - Images over `MAX_TEXTURE_SIZE` are downscaled on import.
- **Tests:**
  - Tool tests: move, scale, two-point scale.
  - Handler tests.
  - e2e (Step 15).

## Step 3: Bridges appear where a road crosses water (`crates/map-source`)

- **New `map-source/src/crossings.rs`**, run after `ground::paint` (`lib.rs:100`).
  - It walks each road's drawn line (`ground::road_line`) over the painted grid.
  - A crossing is a run of **water** cells. A ford gets no bridge.
  - A crossing already covered by a hand bridge is left alone. River town's roads end at its bridges, so its built files stay byte-identical.
- **Rectangle:** axis-aligned, because the sim stores `CellArea`.
  - The axis is the road's main direction over the water.
  - The width is the road's width rounded up to cells (at least `minSide`), centred on the road.
  - Its length is the union of every row's water, grown a cell at a time until both short ends are walkable land (the sim's `bridge_ends` rule), up to 200 m.
  - No fit → error `roads › "Main road" (r1): crosses water at (x, y) where no bridge fits`.
  - More than about 30° off an axis → warning: cross straighter.
- **Names and order:**
  - The bridge is named `<road name> bridge`, then ` 2`, ` 3` for further crossings; an unnamed road gives `Bridge <n>`.
  - New optional `Road.bridges: [{ name?, hp? }]` overrides each crossing in order.
  - Destructibles are ordered hand bridges, derived bridges (road order), then buildings.
  - `FeatureIndex` gets `Place::RoadBridge(road id, n)`.
- **Plumbing:**
  - `compile()` builds one resolved bridge list for `objects::destructibles` and `drawing::draw`.
  - The compiled output gets `bridges: [{ road, n, rect, name }]`.
- **Editor:**
  - The road's Inspector lists its bridges (name, hp).
  - `RectTool.bridgeOnRoad` is replaced by a `proposeBridge(at)` export in `map-wasm` that uses the same function.
- **API:**
  - `map describe` lists derived bridges, and `map check` reports failed crossings.
  - The schema is regenerated; the skill and `maps-src/README.md` say "draw the road across".
- **Tests** in `map-source/src/tests.rs`: crossings on each axis, a diagonal bank, a ford, a hand bridge winning, the name override, no fit, two crossings, and the `small` golden file unchanged.

## Step 4: Missions — format, checks and the AI API (Rust)

- **Layout:** `content/missions/<map>/<id>.json`, where the folder names the map, plus an optional `<id>.example.json`. River town's missions stay where they are.
- **All problems (`sim/src/setup.rs`):**
  - Refactor `validate` into `check(&content, &map) -> Vec<FieldError>`. It collects per section and skips checks whose inputs failed.
  - `validate` returns its first problem, so `Sim::new` behaves as before.
  - Test: three faults → three problems.
  - Mission warnings: an entry within `lint.entryToDeploy` m on foot of a deploy sector (see Step 13).
- **Starter (`sim/src/setup/starter.rs`):**
  - Port `testPlay.ts` to Rust as `starter(map, template) -> MissionSetup`.
  - The game's Test play uses it via `sim-wasm`, and `testPlay.ts` goes.
  - `content/debug/test-play.json` → `content/missions/starter.json`.
- **Schema:** `schemars::JsonSchema` on the setup types under a `schema` feature of `sim`. `harness mission schema` writes `content/missions/mission.schema.json`, and it is checked for being up to date.
- **`harness mission`** (`crates/harness/src/missions.rs`):
  - `new <map> <id>`
  - `check <file> | --all`: every problem as `mission › field: problem` plus a hint, with the map taken from the folder
  - `describe <file>`: sides, deploy and keep, entries used, and per wave the squads, soldiers, armour and arrival time; budget against unit costs, objective, tiers
  - `schema`
  - `battle` and `sweep` infer `--map` from the folder.
- **`npm run check:missions`** runs `mission check --all` plus the schema check, and is added to `check`.
- **`map-wasm`** exports `checkMission` and `starterMission`.
- **Skill `.claude/skills/mission-design/SKILL.md`:** new → edit → check → describe → `harness battle --defense … --seeds 1..40` to set tiers → Test play.
- **Live reload:** SSE `{ kind: 'missionChanged', map, id }`.

## Step 5: The mission editor (`client/src/editor/mission/`)

- **Map | Missions switch** in the file bar. In Missions mode the map is read-only, in the game look with sectors.
  - The mission list: New (starter), Duplicate, Delete, Open.
  - Its own document and undo (`history.ts` over `MissionSetup`), Save, and changed on disk.
- **Map tools** (Tool pattern, Vitest):
  - **Territory:** click a sector to cycle defender ↔ attacker, washed in `--def` / `--att`.
  - **Deploy:** toggle, hatched.
  - **Keep:** toggle, amber outline.
  - **Bridges:** toggle demolish targets.
  - **Home:** drag.
- **Form:**
  - Briefing, with counters for 40 and 400 characters.
  - Objective: none, hold the line, or demolish.
  - Score: weights and tiers.
  - Prep: budget, units and structures.
  - Attack:
    - Doctrine and interval.
    - A waves table of unit, count and entry, with a timeline.
  - Abilities and command points per side.
- **Problems:** `checkMission` on every edit, listed by field. A click focuses the field or sector.
- **Map edits reach missions:**
  - `mission/rename.ts` (pure, tested) rewrites references when a sector, entry or bridge is renamed: territory, deploy, keep, bridges, waves' `from`, defense `wire`/`building`.
  - Sector deletes, splits and merges show the affected missions' problems in a **Missions** section of the map's Problems panel, checked after each compile.
- **Test play mission** saves, waits for the build and opens `./?map=<map>&mission=<map>/<id>`.

## Step 6: The game plays your missions

- `client/src/app/start.ts` globs `content/missions/*/*.json` (not `*.example.json`), keyed `<map>/<id>`.
- **Mission select** (`ui/menu/MissionsScreen.tsx`) gets a **Your maps** section: cards grouped by map, from `MAP_SVGS` and the briefing.
- Best medals are keyed by `<map>/<id>`.
- `?map=X` alone still offers Test play, built by the starter.

## Step 7: Map file management — Save as, Duplicate, Rename, Delete

- **Server (`mapFiles.ts`), each refusing a shipped name as source or target and a target that already exists:**
  - `POST /__maps/copy/<from>?to=<to>`:
    - copies the source, its templates folder, and with `&missions` its `content/missions/<from>/`
    - sets the copy's `name` (title) from the new file name
    - builds it
  - `POST /__maps/rename/<from>?to=<to>`:
    - moves the source, the templates folder and the missions folder
    - removes `content/maps/<from>.{json,drawing.json,svg}`
    - builds `<to>`
  - `DELETE /__maps/file/<name>`: removes the source, built files, templates and missions folder.
- **`harness map build --check`** also fails on built files in `content/maps/` with no source, so a stale rename or delete is caught by `check:maps`.
- **UI:**
  - The Open select becomes an **Open dialog**: your maps with their `.svg` thumbnail, last change and mission count, plus Open, Duplicate, Rename and Delete.
  - Delete confirms and names what goes.
  - **Save as…** (Ctrl+Shift+S) is Duplicate plus Open on the copy, with a "Copy missions" checkbox.
  - With unsaved edits, Save as saves the edits into the copy only.
- **Tests:** handler tests for copy, rename, delete and orphan detection; e2e (Step 15).

## Step 8: Resize the map

- **One implementation, in Rust:** `map_source::edit::resize(source, Edges { left, top, right, bottom }) -> (MapSource, Report)`, in meters, multiples of `cellSize`. Positive grows, negative crops. It is exported via `map-wasm` and offered as `harness map resize <file> --left 50 --top -20 …` for Claude.
- **Every feature shifts by `(left, top)`.**
- **Growing:**
  - Sector vertices on an old edge (within 0.25 m) move to the new edge, so the strip joins the sector already on that edge and coverage stays complete.
  - Entries on an old edge move to the new one.
- **Cropping:**
  - Areas, hills and sectors are clipped to the new rectangle. This is a convex clip, so sector coverage stays complete.
  - Points, labels, buildings and bridges wholly outside are removed and listed in the report.
  - Roads and lines are left alone; `road_line` clamps them already.
- **Size limits:** at most 1,024 cells a side, at least 3 cells.
- **The editor also shifts:**
  - the templates
  - this map's missions, through `mission/shift.ts` (pure): homes and squad `at`/`to` in meters, defense zone cells and structure cells
- **UI:** **Resize…** in the Inspector's map section. Four edge fields and a live outline of the new bounds on the canvas. One undo step for the map; mission shifts are saved with it.
- **Tests (Rust):** grow on each edge keeps coverage; a crop clips and reports; `small` grown and cropped back gives the same grid. Plus `shift.ts` unit tests.

## Step 9: Crash safety

- **Mirroring:** every change to the map or mission history is written, debounced 1 s, to `localStorage` under `zeroline.editor.unsaved.<map>` (and `.<map>/<id>` for a mission) as `{ text, base, at }`, where `base` is the saved text it started from. It is cleared on save and on a discard.
- **On open:** if a mirror exists and differs from the disk, a banner shows *Unsaved edits from 14:32: Restore / Discard*.
  - Restore applies the edits as one undo step.
  - If the disk changed since `base`, the banner says so.
- **Template edits** are saved immediately, so they need nothing.
- **Tests:** the restore decision is a pure function with unit tests; e2e (Step 15).

## Step 10: Selection editing

- **Box select** (Select tool):
  - Dragging on empty ground draws a marquee and selects features wholly inside; Alt selects those that touch it; Shift adds.
  - Locked and hidden lists are skipped, as `pick` does.
- **Copy and paste:**
  - Ctrl+C writes `{ "zeroline": "features", "lists": { … } }` to the clipboard, with an in-memory fallback.
  - Ctrl+V pastes centred at the pointer with fresh ids. Names that collide get ` 2`.
  - Sectors aren't copied, because coverage can't hold. Works across maps.
- **Rotate and scale:**
  - A selection of two or more vertices gets a bounding box. Corners scale it (Shift keeps the aspect, Alt scales about the centre), and a top handle rotates it (Shift snaps to 15°).
  - Vector features transform their points.
  - Buildings and bridges stay axis-aligned and on the grid: scale moves and resizes their rect, rotation moves only their centre.
  - Pure edits `scaleFeatures` and `rotateFeatures` in `doc/edits.ts`. A gesture is one undo step (`group`).
- **Tests:** `doc.test.ts` for the edits; `tools.test.ts` for marquee, paste and handles.

## Step 11: Analyses move to `map-source`

- Move `crates/harness/src/maps/describe/ground.rs`'s `walk` and `distances`, and `crossings.rs`'s road links and water features, into **`map-source/src/analysis/`**. These are pure functions over `MapSource`, `MapDef` and `Map`.
- `harness map describe` calls them, with unchanged output (its test stays green). `map-wasm` exports them for Steps 12 and 13.

## Step 12: Gameplay views

- **Sight:**
  - `map-wasm` exports `sightFrom(map, combat, at, range)`. It builds `sim::vision::SightGrid` and runs `sim::vision::shadowcast::cast`, the code the vision system uses, with the observer's ground as in vision.
  - **Sight tool** (key `O`): click or hold on a point to shade what it sees.
  - The range is picked from content's units (sight or weapon range), as Measure picks ranges.
- **Routes overlay:** from each entry, the walk to each sector's rally point (`analysis::walk`, traced back), drawn as thin lines with their length in meters.
- **Vehicles overlay:** cells a vehicle can't enter, from `content/movement.json` (`passability(map, class)`): fords and forest as the content says.
- **Toggles** sit beside the Ids, Grid and Problems overlays.
- **Tests:** Rust tests for the routes and passability on `small`; a tool test for the Sight tool's effect.

## Step 13: Gameplay warnings

- **`map_source::analysis::lint`** runs in `compile()` and gives **warnings** (the build still passes):
  - a water body with no bridge or ford
  - a road network in more than one piece
  - a sector whose cover share (forest, hill, buildings) is under `lint.sectorCover`
  - an entry within `lint.entryToRally` m on foot of another sector's rally point
  - a sector no vehicle can reach from any entry
- **Thresholds** go in a `lint` section of `content/map-style.json` (tuning values in content).
  - River town is the reference and must come out clean. If it doesn't, the thresholds are set from it, not the map.
- **Mission side:** an entry near a deploy sector, from Step 4's `check`.
- **Display:** the warnings show in Problems, `map check` and `describe`.
- **Tests:** one map per warning, plus River town clean (`river_town` in its test name, so it runs with `test:river`).

## Step 14: Help

- Each Tool gets a one-line `hint`, shown in the status bar while it's active, e.g. *Click to add points · Alt for a corner · Enter to finish*.
- **`?`** (and a button) opens a help panel with:
  - tools and keys, from `TOOL_KEYS`
  - modifiers
  - camera controls
  - file shortcuts
- The panel lives in `ui/Help.tsx`, with its text in `ui/help.ts`, written by hand.
- **Test:** every `TOOL_KEYS` entry and every Tool has a help line and a hint.

## Step 15: Editor e2e coverage

- Split `e2e/editor.spec.ts` into one test per flow, on the preview server with `ZEROLINE_MAPS_DIR`:
  - **Protection:** River town absent, `?map=river-town` → New dialog.
  - **Open:** open a second fixture map.
  - **Changed on disk:** write the file from the test. With the document clean it reloads; with it dirty a banner shows, then Reload, and Keep mine.
  - **Templates:** add, move, opacity, reload (restored), remove.
  - **File management:** Save as, rename, delete.
  - **Resize:** grow, and no problems.
  - **Recovery:** edit, reload without saving, Restore.
  - **Selection:** marquee, then copy and paste.
  - **Missions:** new mission, territory by clicking, a wave, no problems, saved.
  - **Test play:** opens `./?map=<name>` in a new page. Build is off on the preview server, so the test checks the save and the opened URL only.
- **Game:** a fixture user mission opens from **Your maps** and reaches prep.

## Step 16: Docs

Update:
- `maps-src/README.md`: bridges, templates, shipped maps, resize, warnings
- `content/README.md`: mission folders, schema, starter, `lint`
- `docs/architecture.md` §4.9
- `CLAUDE.md`: `harness mission …`, `map resize`, `check:missions`
- both skills

---

## Order and test groups

| Step | Depends on | Run after `test:fast` |
|---|---|---|
| 1 Protection | — | `test:e2e` |
| 2 Templates | 1 | `test:e2e` |
| 3 Bridges | — | `test:river`, `check:maps` |
| 4 Mission core | — | `test:slow`, `test:river`, `test:determinism` |
| 5 Mission editor | 1, 4 | `test:e2e` |
| 6 Game plays missions | 4 | `test:e2e` |
| 7 File management | 1 (and 2, 4 for what it moves) | `test:e2e`, `check:maps` |
| 8 Resize | 4, 5 (mission shift) | `check:maps` |
| 9 Crash safety | 5 | — |
| 10 Selection editing | — | — |
| 11 Analyses move | — | — |
| 12 Gameplay views | 11 | `test:determinism` (only if a sim function's signature changes) |
| 13 Gameplay warnings | 11 | `test:river`, `check:maps` |
| 14 Help | after the tools exist | — |
| 15 E2E | each flow's step | `test:e2e` |
| 16 Docs | all | — |

Each step is its own commit, with `npm run check` green at the end. Steps 3, 4, 10 and 11 have no dependencies and can go first or in parallel.

## Verification (end to end)

- `npm run editor`: River town isn't in Open, and `?map=river-town` → New dialog.
- Make `test-valley`:
  - add a photo, scale it by two points to 400 m, set it to 40 %, and trace a river and a road across it
  - a bridge appears; rename it on the road
  - remove the image and add another
  - reload: map and template are restored
- Grow the map 100 m west: the features, template and missions shift, and there are no problems.
- Box-select a village, copy it, paste it elsewhere, rotate it 30°.
- Close the tab with edits, reopen, Restore.
- Turn on Sight, Routes and Vehicles. A river with no crossing gets a warning.
- **Missions:**
  - New mission; territory, deploy and keep by clicking; demolish the new bridge; add waves
  - no problems; Test play mission reaches prep
  - the mission appears under **Your maps**
- Save as `test-valley-2` with its missions, rename it, delete it. `check:maps` reports no orphans.
- **Claude's path:**
  - `harness map new` → a road across a river → `map check` (bridge derived) → `map resize --left 50`
  - `harness mission new test-valley hold` → `mission check` and `describe`
  - `harness battle --mission content/missions/test-valley/hold.json --seeds 1..10`, with the map inferred
- `npm run check`: `check:maps` with River town's built files unchanged and clean of warnings, `check:missions`, `test:e2e`, `test:determinism`.

## After the slice (not planned here)

- turned buildings and bridges (cell footprints in the sim)
- walls and fences, single trees
- elevation in the simulation
- more objective kinds and scripted events
- mission modifiers
- a player-facing editor in Electron
- map generation
- an MCP server that drives the open editor
- "Save my prep as the mission's example defense" from the game

## Risks

| Risk | Mitigation |
|---|---|
| Diagonal crossings give odd square bridges | A warning, plus a hand bridge override. Turned bridges come after the slice. |
| Derived bridges shift building indices in command logs | Hand bridges first, then derived. River town has none. `describe` prints indices. |
| `validate` → `check` changes a River town error path | `validate` = first of `check`. Setup tests, `test:river`, `test:slow`. |
| Large tracing images exceed the GPU texture size | Downscale on import. |
| Analyses and mission checks slow the live compile (about 0.7 s for River town) | Both run in the compile worker after the map. The walk is one Dijkstra per entry. Time it in the Problems header, and move lint behind its own message if it costs over 10 %. |
| Resize or crop breaks sector coverage | Edge-vertex snapping plus convex clipping, with Rust tests that every grow and crop keeps coverage. |
| Rename, delete and Save as touch many files | Done only on the server, refused for shipped names, with handler tests and the orphan check in `check:maps`. |
| Lint warnings on River town | Thresholds are set from River town, the reference map. |
