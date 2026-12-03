# M11.3a: Vector maps and map editor — detailed plan

## Context

Maps are drawn in Tiled as a grid of 8 px terrain tiles (`maps-src/river-town.tmj`) and imported by `harness import-map` into `content/maps/*.json` (`MapDef`: rows of terrain symbols, a sector grid, cell rectangles for buildings and bridges, points). The client paints the terrain one pixel per 2 m cell with nearest-neighbour scaling (`client/src/render/TerrainLayer.ts`, `terrainPixels.ts`), so the battlefield, the minimap and the mission cards look pixelated. Only roads are vectors (M11.2, Decision 5).

This stage makes maps **vectors**: smooth roads, polygons for terrain, rectangles for houses. They look like the [MapTiler Basic GL style](https://github.com/openmaptiles/maptiler-basic-gl-style), with **contour lines** for hills, and are **rasterized** into the grids the simulation needs. A custom editor replaces Tiled. Claude can design maps through a file format and a CLI made for it, and the editor shows how the map looks in the game.

It comes before M11.3 (art pass), because the art pass restyles a map that this stage redraws.

**M11.3a is done when:**
- River town is authored in the new format, builds to a `MapDef` with bridges, ford, entries, rally and staging points unchanged, and passes `test:river`, `test:slow` and `test:balance` (re-tuned where the smoothed shapes moved something)
- the game draws River town from vectors in the MapTiler look, with contour lines on its hills, and nothing on the battlefield, minimap or mission cards is pixelated
- a new map can be made in the editor (roads, areas, hills, houses, bridges, sectors, points, approach arrows) and played with **Test play**
- Claude can make a map with `harness map new | check | preview | describe` and the source file alone, and the open editor shows its edits live
- Tiled, its importer and its files are gone
- `npm run check` passes

M11.3a builds:
- **`crates/map-source`:** the source format, its compiler (curves, rasterization, contours, styling) and its checks
- **the map look:** `content/map-style.json` after MapTiler Basic, a display list, a Pixi painter for it and an SVG writer
- **the editor:** `client/editor.html`, run with `npm run editor`
- **the AI API:** `harness map` subcommands, a JSON Schema, live reload, a project skill
- **River town, moved over**

**Not in M11.3a:**
- **Rotated buildings and bridges.** The sim stores them as axis-aligned cell rectangles (`CellArea`), and that stays. The format carries `angle` (always 0) so rotation can follow; it needs cell footprints in the sim (garrison seats, the bridge blast, the bridge checks).
- **Elevation in the simulation.** A hill stays one flat terrain kind with its sight and range bonus. Heights exist only for the contour lines.
- **The rest of the art pass:** unit and structure sprites, effects, final fog and territory look (M11.3). This stage only recolours what must change to read on light ground.
- **A player-facing editor** in the game, and an MCP server that drives the open editor.
- **Later, in this order of value:** walls and fences (they need a ground kind), single trees, a line-of-sight preview using the sim's vision, deploy zones and objective markers on the map, mission editing (waves), map templates or generation.

## Status: Steps 1 to 7 done

**Step 1 (the compiler)** is built: `crates/map-source` reads the format below, flattens curves, paints the terrain grid, builds sectors, destructibles and points, runs `sim::map::validate`, and reports every problem by list and feature (`error: bridges › "Ferry" (x1): has no water under it`). `harness map build | check` writes or checks `content/maps/<name>.json`. The Tiled importer now uses the moved rasterizer, so there's one copy of it until Tiled goes in Step 3. Two things differ from the plan:
- **No diagonal-gap closing.** Movement already never cuts a corner past a blocked cell (`movement/flow_field.rs`, `cuts_corner`, with a test), so water that touches only at a corner already stops soldiers.
- **The minimum-width check uses a round brush and ignores tips.** A square block calls every rounded shape thin along its whole edge. A cell is thick when a disc of the minimum width, wholly inside the feature, covers it, and only thin stretches longer than the minimum width are reported. A pointed end or a corner is never reported; a corridor is.

`content/map-style.json` holds both what the compiler needs and the look: each area, line and road kind has its terrain, the terrains it paints over, and its paint; then lane and shoulder widths, minimum widths, contour lines, building and bridge looks and defaults, and label kinds.

**Step 2 (the look)** is built: `map_source::drawing` turns a source into the display list (`ground`, `structures`, `labels`), `contours` traces the hills, `svg` writes it, and `overlay` adds the previews' grid, sector and id views. `harness map build` now writes `<name>.json`, `<name>.drawing.json` and `<name>.svg`; `harness map preview` renders `game`, `grid` or `sectors`, with `--ids`, `--crop` and `--scale`, to PNG (resvg, bundled Noto Sans) or SVG. A 600 × 400 m map renders in a fifth of a second. Where it differs from the plan:
- **Hills rise to their deepest point,** not over a fixed 30 m ramp: a fixed ramp gave every big hill a flat top. Each hill's height is a smoothstep of depth over its deepest point, blurred (three box blurs, an eighth of its narrower side) so the lines come out round instead of following the outline's corners, then scaled so the top still reaches the hill's height. `ramp` left the style.
- **Labels don't overlap.** They're placed by priority (the map's own labels, road names, water names, contour heights); text along a line takes the straightest spot that's free, or is left out.
- **No hill shading** yet: the plan made it optional and off by default.
- **Buildings and bridges are in the display list** as `structures`, for the SVG and the editor; the game keeps drawing its own, which change in play.

**Step 3 (River town)** is done: `maps-src/river-town.map.json` builds `content/maps/river-town.json`, `.drawing.json` and `.svg`, and Tiled is gone (the importer, its fixtures, `maps-src/*.tmj`, the tileset, its `.gitattributes` lines, `import-map` and `npm run import:maps`; `npm run build:maps` and `check:maps` run `harness map build`). A temporary `harness map from-tiled` traced each terrain region of the Tiled grid into an outline, simplified it (Douglas-Peucker, 2 m), rounded its sharp turns (8 m fillets) and marked it smooth, and was removed once the source was right. What came out:
- **Pinned cells are checked, not assumed.** The pins were each bridge's cells and the cells just past its ends, and the ford with its neighbours. An outline was smoothed all over if, rasterized, it left every pinned cell as it was; otherwise the outline near the pins stayed straight with sharp corners, as simple as the pinned cells allowed. Bridges, their ends, the ford and its banks match exactly; so do sectors, destructibles, entries, rally and staging points. Elsewhere 537 of 64,000 cells changed, each next to the kind it became: forest 9,295 → 9,262, water 2,483 → 2,484, hill 1,899 → 1,943, road 2,332 → 2,292 (the roads are smooth curves now, ending straight at their bridges).
- **The ford is its own area, not water under a ford.** The ford's fill is translucent, so the water stops at its edges; the woods on the east bank reach under the river (2 cells) so smoothing leaves no strip of open ground between them, but not under the ford. The ford came out as a parallelogram, and the bank wood was fixed by hand to share its slanted edge.
- **The two one-cell lines of trees are `hedgerow` lines** (2 m), exact, gap included. The hill is one `hills` entry, 15 m high.
- **Destructibles are bridges first, then buildings** (Step 1 had buildings first): a destructible's id is its place in the list, and command logs name bridges by it.
- **Source files are written one feature per line** (`map_source::source_json`), whole meters without `.0`, so `from-tiled`, `map new` and the editor write the same layout.

Baseline (Tiled map) and after, 40 seeds:

| Battle | Tiled | Vector |
|---|---|---|
| *Hold the line*, example defense | won 30 (Gold 8, Silver 10, Bronze 12) · lost 10 (West road 9, Church hill 1) | won 31 (Platinum 2, Gold 11, Silver 7, Bronze 11) · lost 9 (West road 9) |
| *Hold the line*, example defense and respond file | won 34 (Platinum 2, Gold 9, Silver 9, Bronze 14) · lost 6 (West road 5, Church hill 1) | won 36 (Platinum 4, Gold 13, Silver 6, Bronze 13) · lost 4 (West road 4) |
| *Delay and demolish*, its defense and respond file | won 29 (Gold 29) · lost 11 (bridges standing 8, West road 3) | won 28 (Gold 28) · lost 12 (bridges standing 6, West road 4, force gone 1, Church hill 1) |

`test:river`, `test:slow` and `test:balance` pass on the new map with no re-tuning. On the Tiled map `test:balance` had one failure (`abilities_help_and_each_one_kills`: 17 wins with abilities, 18 without); on the vector map all six pass.

**Step 4 (the game draws vectors)** is done: `render/ground/` paints a display list (`paintDrawing`, `paintGround`, `paintFigures`; text set in Noto Sans at 12 px a meter and scaled down, so it's sharp at the closest zoom; dashes cut in `dashes.ts`, as SVG would). The editor uses the same painter. `TerrainLayer` draws the ground, then the game's own bridges and buildings in the style's paint (`content/map-style.json`'s `buildings` and `bridges`, passed in by `app/`), then the labels. `terrainPixels.ts`, `roads.ts` and `edges.ts` are gone. The minimap and the mission cards show `<name>.svg`. `MapDef.roads` left the sim, `validate`, the compiler (whose road tests now check the drawn line) and `river-town.json`. `start.ts` loads `<name>.json`, `.drawing.json` and `.svg` by name (`?map=<name>`, River town by default) and waits for the font. The palette moved to light ground: the sides in the UI's `--def` and `--att`, marks, sector lines and labels in ink with a light halo, amber for orders and the sectors to keep, and a lighter grey fog and deployment veil. Still blocky, and left for M11.3's fog and territory look: the fog's edge (one texel per sight cell) and the sector borders and front line (cell edges).

**Step 5 (the editor's shell)** is built: `client/editor.html` and `client/src/editor/` (`doc`: the document, its pure edits, undo over immutable snapshots in which a gesture's edits fold into one step, and a passive Zustand store; `canvas`: the Pixi stage with the game's camera maths and input, `render/ground`'s painter, the sim-grid view and the overlay; `ui`: file bar, tools, layers, inspector, problems; `start.ts` wires them). `client/vite/mapFiles.ts` lists, reads and atomically writes `maps-src/*.map.json` on the dev and preview servers, streams `changed` and `built` events (server-sent events rather than HMR, so the preview server and the e2e test have them too) and, on the dev server, runs `harness map build` on a saved file. `ZEROLINE_MAPS_DIR` points it elsewhere (the e2e test uses a temp folder). Where it differs from the plan:
- **`map-wasm` is a crate of its own.** With the compiler in it, `sim.wasm` grew from 977 to 1,336 KB; now the game's stays at 977 KB and the editor loads `map.wasm` (479 KB). It exports `MapCompiler` (the style parsed once, then `compile(source) → built { map, drawing, problems, report } | unbuilt { problems, report }`), `flattenPath` and `formatSource` (the file text, laid out as `harness map` writes it).
- **The compile runs in a worker, newest source only.** River town takes about 0.7 s natively, so it can't run every frame: the outlines and handles follow the pointer at once, and the look, the grid and the problems follow when the compile is done (the Problems header shows its time).
- **Sectors are a layer, not an overlay.** Shown, open ground picks the sector under it; hidden, it doesn't.

**Step 6 (the tools)** is built, each in `editor/tools/` with Vitest tests (`tools.test.ts`: a fake context, pointer events in, document edits out; `doc.test.ts` for the edits and the history): select (pick, add with Shift, move, drag a point with snapping to other features' points, add a point at a segment's middle, Alt-click a corner, Delete a point or the selection, Ctrl+D, widen a road by whole lanes, resize a rectangle), road, area, hill, line and approach (click or freehand, continue a road from either end, junctions as shared points), building and bridge (drag on the cell grid; a click proposes the bridge over the water under a road), entry, rally and staging points, labels, split and merge sectors (each piece keeps one rally point), measure with the weapons' ranges. Tool letters avoid W, A, S and D, which pan.

**Step 7 (the AI API)** is built: `harness map new | describe | schema` (`maps-src/README.md`), `maps-src/map.schema.json` (written and checked by `build:maps` / `check:maps`), the skill `.claude/skills/map-design/SKILL.md`, and **Test play**: the game opens `?map=<name>` without missions of its own on a mission made by `app/testPlay.ts` from `content/debug/test-play.json` (the attacker holds the sectors its entries are in unless that's every sector, the defender deploys in the rest, every wave from every entry); the editor saves, waits for the build and opens it.

## Decisions

1. **Buildings and bridges stay axis-aligned**, snapped to the 2 m grid, so the simulation doesn't change. See *Not in M11.3a*.
2. **The editor is a separate page**, an author tool: `client/editor.html`, `npm run editor`. A dev-only Vite plugin reads and writes `maps-src/`, and the page reloads when its file changes on disk.
3. **River town is converted, smoothed and re-checked.** A one-time converter traces the Tiled grid into polygons and smooths them. Bridges, the ford, entries, rally and staging points stay exact; the rest may move by a cell where the smoothing says so. The river tests and balance are re-run against a baseline taken before the change.
4. **The game uses MapTiler's light palette as is.** Units, fog, territory and previews get colours that read on light ground.
5. **One compiler, three dumb painters.**
   ```
   maps-src/<name>.map.json   (vector source: the only thing anyone edits)
           │  crates/map-source  (pure Rust; also exported to WASM)
           ├─► content/maps/<name>.json          MapDef: grids for the sim (unchanged, minus `roads`)
           ├─► content/maps/<name>.drawing.json  display list for the client painter
           └─► content/maps/<name>.svg           the same display list as SVG: minimap, mission cards, PNG preview
   ```
   - `map-source` owns parsing, curve flattening, rasterization, contours and styling (from `content/map-style.json`). It emits a *display list* of three primitives: `Fill { rings, color, alpha }`, `Stroke { points, width, color, alpha, cap, join, dash }` (width in meters) and `Label { text, at, angle, size, color, halo }`.
   - The Pixi painter (game and editor), the SVG writer (Rust) and the PNG preview (resvg on the SVG) only interpret it. Style logic and curve maths exist once, so the road cells always lie under the drawn road.
   - Buildings and bridges are not in the display list: they change state in play, so the client's destructibles layer keeps drawing them, restyled.
6. **The simulation is untouched.** It reads only `MapDef`. `sim::map::validate` stays the one semantic validator; `map-source` runs it and maps each problem back to the feature (id, name, position) that caused it, as `import_map/report.rs` does for Tiled objects today. `MapDef.roads` goes: the client draws roads from the display list.
7. **Dependencies:** `content → sim → map-source → sim-wasm → client`, and `harness → map-source`. `map-source` types derive `Tsify` under a `ts` feature, so the editor's source types are generated. `sim-wasm` exports `compileMap(source, style) → { map, drawing, problems }` and `flattenPath(points, smooth, closed)` for the editor; the game's worker never calls them. If they make the game's WASM noticeably bigger, they move to a crate of their own.
8. **The importer's rules move, not change.** `import_map/raster.rs` (`cells_inside`, cell centre inside, half-open edges) and the road rule from `convert/roads.rs` (cell centre within `width / 2`; water and fords untouched) move into `map-source` with their tests.

## The source format (`maps-src/<name>.map.json`)

Meters throughout, y down, north first. Every feature has a stable `id` and, where the game shows or references it, a `name`: missions keep referring to sectors, bridges and entries by name. Everything optional has a default, so a hand- or AI-written file stays short. A JSON Schema is generated (`schemars`) to `maps-src/map.schema.json`.

```jsonc
{
  "format": 1, "name": "River town", "cellSize": 2,
  "size": { "width": 640, "height": 400 },
  "elevation": 100,                                   // base height, for contour labels
  "areas":    [ { "id": "a7", "name": "Mill woods", "kind": "forest", "smooth": true,
                  "points": [[412,250],[460,231],[498,270],[455,318]], "corners": [3] } ],
  "hills":    [ { "id": "h1", "name": "Church hill", "height": 15, "smooth": true, "points": [...] } ],
  "lines":    [ { "id": "l1", "kind": "river", "width": 14, "smooth": true, "points": [...] } ],
  "roads":    [ { "id": "r1", "name": "Main road", "class": "secondary", "lanes": 2, "smooth": true, "points": [...] } ],
  "buildings":[ { "id": "b3", "name": "Inn", "rect": [120, 84, 12, 10], "angle": 0, "capacity": 8 } ],
  "bridges":  [ { "id": "x1", "name": "Town bridge", "rect": [404, 196, 32, 8] } ],
  "sectors":  [ { "id": "s1", "name": "Old town", "points": [...] } ],
  "points":   [ { "id": "p1", "kind": "entry", "name": "Main road", "at": [638, 200] } ],
  "approaches":[ { "id": "ap1", "entry": "Main road", "smooth": true, "points": [...] } ],
  "labels":   [ { "id": "t1", "kind": "place", "text": "KIENHORST", "at": [300, 120], "angle": 90 } ]
}
```

- **Curves:** `smooth: true` makes the line or ring a centripetal Catmull-Rom spline *through* the points, so what you click is where the road goes. `corners` lists vertices that stay sharp. `map-source` flattens curves to 0.25 m.
- **Area kinds are data** (`content/map-style.json`): each kind names the terrain it rasterizes to and its paint. The slice's kinds: `forest`, `water`, `ford`, `open` (a clearing cut into what's below), and look-only kinds that rasterize to `open`: `field`, `grass`, `residential`, `sand`. A new look-only kind is a JSON edit.
- **Hills** are their own list: polygons in the editor, `hill` cells in the grid, contour lines in the look. Nested hills stack their heights.
- **Line kinds:** `river` → water, `stream` → ford, `hedgerow` → forest.
- **Road classes:** `primary`, `secondary`, `minor`, `track` → road cells; `path` is look-only. Width is `lanes × laneWidth + 2 × shoulder` from the class (style JSON), or an explicit `width`.
- **Paint order for the grid:** areas in list order (later wins), then hills, lines, roads (over open, forest and hill, never over water or a ford, as today). Buildings and bridges become `DestructibleDef`s with a `CellArea`; the terrain under them is what's left when they're destroyed (unchanged).
- **Approaches** are an entry plus a drawn path. `client/src/app/approaches.ts` uses them in prep instead of the straight entry-to-nearest-cell arrow when the map has one for that entry.

### Rasterization and minimum sizes (cell = 2 m)

| Feature | Rule | Minimum |
|---|---|---|
| Area, hill | cell centre inside | 6 m wide everywhere (3 cells), 36 m². Hills: 20 m wide (a warning), so the contours have room |
| River | cell centre within `width / 2` (water that touches only at a corner already stops soldiers: movement never cuts a corner past a blocked cell) | 6 m wide |
| Road, line | cell centre within `width / 2` | road 3 m, hedgerow 2 m; a path has no cells |
| Building | rectangle snapped to 2 m | 4 × 4 m |
| Bridge | rectangle snapped to 2 m; the existing checks (water under it, longer than wide, land at both ends) | 4 m wide |
| Sector | cell centre inside; every cell covered once (the existing coverage check) | 3 cells wide |
| Vertices | snapped to 0.5 m; consecutive points at least 2 m apart | |

"Too thin" is checked on the rasterized cells, as a warning: a cell is thick when a disc of the minimum width, lying wholly inside the feature, covers it. Thin stretches longer than the minimum width are reported with their size and first position; a pointed end or a corner isn't. The editor outlines the spot in red.

### Hills → contour lines

- `map-source` builds a heightfield on a 1 m grid: `elevation`, plus for each hill `height × smoothstep(distance inside its edge / ramp)`. The ramp comes from the style (default 30 m); the distance from a deterministic distance transform.
- Marching squares draws a line every `interval` (style, default 2.5 m), smoothed by two Chaikin passes.
- Every fourth line is an index contour: thicker, and labelled with its height (`100`, `110`) along the line at its longest calm stretch, as on a topographic map.
- A faint hill shading wash is a style option, off by default.

## The style (`content/map-style.json`, after MapTiler Basic)

Draw order and colours follow MapTiler Basic's `style.json`. Its code is BSD-3-Clause and its design CC BY 4.0, © MapTiler, © OpenMapTiles: credited in the style file's header, `README.md` and the game's credits. Widths are converted from pixels at a zoom to meters at game scale.

| Layer | Paint |
|---|---|
| background (open ground) | `hsl(47,26%,88%)` |
| residential | `hsl(47,13%,86%)` α 0.7 |
| grass, forest, field, sand | grass `hsl(82,46%,72%)` α 0.45 · forest the same colour at α 1 · field `#eae0d0` · sand `rgb(232,214,38)` α 0.3 |
| water, river, ford | `hsl(205,56%,73%)` · ford the same at α 0.7 with a dashed edge |
| contours | olive-tan (Basic has none; taken from a topographic reference), labels in the same colour |
| roads | primary and secondary `#fff`, minor and track `hsl(0,0%,97%)`, path dashed `[1,1]`; no casing (as Basic) |
| bridges | casing `#dedede`, deck `#fff` |
| buildings | `rgb(222,211,190)`, outline `rgba(212,177,146,0.5)`; rubble a darker variant |
| labels | Noto Sans (OFL, bundled, so preview and game text match); places `hsl(0,0%,25%)`, road names uppercase `#000`, white halo 2 |

## The editor (`client/editor.html`, `client/src/editor/`)

- **Structure:** a second app root beside `client/src/app/`.
  - `editor/doc`: the document as a Zustand store with undo and redo over immutable snapshots
  - `editor/tools`: the `Tool` pattern (pointer and keys in, edits out)
  - `editor/canvas`: the Pixi stage, with the shared ground painter and the handles
  - `editor/ui`: React toolbar, layers list, inspector and problems list
  - It may import `render/ground`, `ui/kit` and `bridge`. Nothing in the game imports `editor/`. Rules for both go into `client/.dependency-cruiser.cjs`.
- **Files:** a dev-only Vite plugin (`client/vite/mapFiles.ts`) lists, reads and atomically writes `maps-src/*.map.json`. After a save it runs `harness map build` on that file in the background. A file watcher sends a `map-changed` HMR event, and the editor reloads the file, or shows *Changed on disk: reload / keep mine* when it has unsaved edits. That's how you watch Claude's edits land.
- **Live compile:** every edit (at most once a frame) calls the WASM `compileMap`, so the grid view, the preview and the problems list are always current.
- **Views:**
  - *Edit:* vectors with handles
  - *Sim grid:* each cell in the colour of the terrain and sector the simulation will see
  - *Game preview:* the game's own ground painter, destructibles layer and sector borders at game zoom, no handles
  - overlays: sectors, ids, a 50 m coordinate grid, problems
- **Tools:**
  - *Road:* click to add points (smooth; Alt-click for a corner), double-click or Enter to finish, Esc cancels. Starting on a road's end continues it; clicking a road's body makes a junction (a shared point). A selected road: drag its points, click a segment's middle to insert one, Del removes one, drag its edge to widen it (snaps to lanes). Inspector: name, class, lanes 1–4, width override, smooth.
  - *Area and hill:* pick a kind, click points or drag freehand (simplified to a few smooth points), close on the first point or with Enter. Raise and lower in the layers list.
  - *Line:* river, stream or hedgerow, with a width.
  - *Rectangle:* a building or bridge, dragged and snapped to the 2 m grid. Hp and capacity default from the footprint (values in `content/`), editable. *Bridge on road:* clicking where a road crosses water proposes the bridge's rectangle.
  - *Points:* entry, rally, staging.
  - *Sectors:* the map starts as one sector. Draw a line across one to split it; select two to merge them. Coverage stays complete.
  - *Approach arrow, label, measure* (distance in meters, with range rings for the weapons in `content/`), and select, move, duplicate, delete, layer visibility and lock, snapping (grid, other features' points), pan and zoom as in the game.
- **New map:** name, size in meters (a multiple of 2 m, at most 1024 cells a side, as `validate` allows), base elevation.
- **Test play:** opens the game on this map with a debug mission (`?map=<name>`; `start.ts`'s `loadMap` takes a name instead of loading only River town).

## The AI API

So Claude can work without the GUI and see what it made:
1. **The source format** above: meters, names, defaults, smooth flags, a JSON Schema.
2. **`harness map`** (it replaces `import-map`):
   - `new <name> --size 640x400` writes a valid file: one sector, one entry, one rally point
   - `build [file | maps-src]` writes the three outputs; `--check` fails if they're out of date (`npm run build:maps`, `npm run check:maps`)
   - `check <file>` prints every problem with the feature's id, name and position in meters and a hint, and exits non-zero
   - `preview <file> --out x.png [--view game|grid|sectors] [--ids] [--crop x,y,w,h] [--scale n]` writes a PNG to look at; `--ids` adds feature ids and a labelled 50 m grid, so coordinates can be read off it
   - `describe <file>` prints features by kind with bounds and area, terrain share per sector, sector adjacency, road connectivity, river crossings, and on-foot distances from each entry to each sector
3. **Live reload** in the open editor.
4. **A project skill**, `.claude/skills/map-design/SKILL.md`: `new` → draw → `check` → `preview` → iterate → `harness battle` with a debug mission on the new map.

## Step 1: The compiler (`crates/map-source`, `crates/harness`)

- Types (serde, `deny_unknown_fields`; Tsify comes with the editor in Step 5), curve flattening, rasterization (moved from `import_map/raster.rs` and `convert/roads.rs`, with their tests), minimum sizes, sectors, destructibles, points.
- `sim::map::validate`, with its problems mapped to features.
- Fixtures: `small.map.json` → a golden `small.json`; `broken.map.json` → a golden problems text.
- `harness map build | check`.

## Step 2: The look (`content/map-style.json`, `crates/map-source`, `crates/harness`)

- The style file, the display list, contours from hills, the SVG writer, `harness map preview` (resvg, bundled Noto Sans).
- A golden display list for the small fixture; a contour test (a round hill gives closed rings at each interval).

## Step 3: River town (`maps-src/river-town.map.json`)

- **First a baseline:** `harness battle` for both missions with the example defense, seeds 1..40, recorded here.
- `harness map from-tiled` (temporary) traces the Tiled grid into one polygon per terrain region, simplifies it and marks it smooth. Roads, destructibles, points and sectors carry over by name.
- A grid diff report per terrain kind. Bridges, the ford, entries, rally and staging points must match exactly. Fix by hand where smoothing moved cover that matters (bridge ends, gaps in the hedgerow).
- Then `test:river`, `test:slow`, `test:balance` and the baseline battles again; fix what moved.
- Remove Tiled: `crates/harness/src/import_map.rs` and `import_map/`, its fixtures, `maps-src/*.tmj`, `terrain.tsj` and `terrain.png`, the `.gitattributes` lines, and `from-tiled` itself.

## Step 4: The game draws vectors (`client/src/render`, `client/src/app`, `client/src/ui/hud`, `crates/sim/src/map`)

- `render/ground/`, a Pixi painter for the display list (labels as text), replaces the pixel texture in `TerrainLayer.ts`. `terrainPixels.ts`, the road cover in `roads.ts` and the `edges`-based hill contours go.
- The destructibles layer is restyled.
- `app/mapPicture.ts` and `ui/hud/MapView.tsx` show `<name>.svg`; `image-rendering: pixelated` leaves `hud.css`.
- `MapDef.roads` leaves `sim/src/map/def.rs` and `validate`.
- `palette.ts`: unit, fog, territory and preview colours that read on light ground.
- `start.ts` loads a map by name.

## Step 5: The editor's shell (`crates/sim-wasm`, `client/editor.html`, `client/src/editor`, `client/vite`)

`compileMap` and `flattenPath` in `sim-wasm`; Vite's multi-page config; the file plugin and watcher; canvas, camera, the three views, the problems list; open, new, save.

## Step 6: The editor's tools (`client/src/editor/tools`, `client/src/editor/ui`)

The tools above, each with Vitest tests in the style of `client/src/tools/tools.test.ts`: a fake context, pointer events in, document edits out.

## Step 7: The AI API (`crates/harness`, `maps-src`, `.claude/skills`)

`new`, `describe`, the JSON Schema, the skill, Test play.

## Step 8: Docs

`maps-src/README.md` rewritten (the authoring guide and every check), `docs/architecture.md` §4.9, the layout and commands in `CLAUDE.md` and `README.md`, `content/README.md`.

## Order of work

Steps 1–4 in order: each depends on the one before, and River town can't move before the compiler and the look exist. Steps 5–7 can start once Step 2 is done; Step 6 needs Step 5. Step 8 goes with each step it documents and is finished last. Each step ends with `npm run test:fast` green and can be committed on its own.

## Risks

| Risk | Mitigation |
|---|---|
| Smoothed shapes shift River town's balance | Pinned features, the grid diff, and the baseline battles before and after |
| 3,000 dots, fog and the territory wash don't read on light ground | Recolour in Step 4, judged in the game preview; M11.3 finishes it |
| Many polygons, contours and labels cost frame time | Built once per map; `cacheAsTexture` per zoom band if the budget suffers |
| Axis-aligned houses look stiff beside curved roads | Accepted until rotation lands (*Not in M11.3a*) |

## Files created or changed (representative)

- **New:** `crates/map-source/`, `content/map-style.json`, `maps-src/river-town.map.json`, `maps-src/map.schema.json`, `client/editor.html`, `client/src/editor/`, `client/src/render/ground/`, `client/vite/mapFiles.ts`, `.claude/skills/map-design/SKILL.md`.
- **Changed:** `crates/harness/src/main.rs`, `crates/sim/src/map/def.rs` and `validate.rs` (roads out), `crates/sim-wasm/src/lib.rs`, `client/src/render/TerrainLayer.ts`, `Renderer.ts`, `palette.ts`, `client/src/app/start.ts`, `mapPicture.ts`, `approaches.ts`, `client/src/ui/hud/MapView.tsx`, `client/vite.config.ts`, `client/.dependency-cruiser.cjs`, `package.json`, `content/maps/river-town.json` (rebuilt).
- **Removed:** `crates/harness/src/import_map.rs` and `import_map/`, `crates/harness/tests/maps/*.tmj`, `maps-src/*.tmj`, `*.tsj`, `*.png`, `client/src/render/terrainPixels.ts`.

## Verification

- `cargo test -p map-source` (goldens, rasterization, minimum sizes, contours, problem mapping); `npm run test:fast` after each step.
- `npm run build:maps`, then `npm run check:maps` says up to date.
- `harness map preview maps-src/river-town.map.json --out river-town.png`, looked at next to a topographic reference; `--view grid` next to the old grid.
- River town: the grid diff report, `test:river`, `test:slow`, `test:balance`, and the baseline battles before and after.
- `test:determinism` (sim-wasm changed); `test:e2e` plus a new Playwright smoke test for the editor (open, draw a road, save, reload); `npm run check`.
- By hand: `npm run editor`; draw a road, a forest, a hill and a house; save; look at the sim grid and the game preview; press Test play. Then edit the `.map.json` in another window and watch the editor reload.
