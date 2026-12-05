# Maps

A map is a vector source, `<name>.map.json` in this folder, built into what the game reads:

```
npm run build:maps      # every .map.json here → content/maps/<name>.json, .drawing.json, .svg
npm run check:maps      # fails if content/maps is out of date, or holds a map whose source is gone (part of npm run check)
```

- `content/maps/<name>.json`: the simulation's grids (`MapDef`)
- `content/maps/<name>.drawing.json`: how the map looks, for the game to draw
- `content/maps/<name>.svg`: the same picture, for the minimap and mission cards

Commit the source and the three built files together. Never edit the built files by hand.

To look at a map while working on it:

```
cargo run -p harness --release -- map check maps-src/river-town.map.json
cargo run -p harness --release -- map preview maps-src/river-town.map.json --out river-town.png
```

`preview` draws the map as the game shows it (`--view game`, the default), as the simulation sees it, one colour per cell (`--view grid`), or with its sectors and points (`--view sectors`). `--ids` adds every feature's id and a labelled 50 m grid, `--crop x,y,w,h` (meters) a part of the map, `--scale n` pixels per meter.

To start a map, or read one without looking at it:

```
cargo run -p harness --release -- map new my-map --size 640x400
cargo run -p harness --release -- map describe maps-src/my-map.map.json
```

`new` writes `maps-src/my-map.map.json` (never over an existing file): one sector over the whole map, an entry on its east edge and a rally point in its middle, so it builds from the start. `--title` sets the name the game shows (default: `My map`), `--elevation` the height of open ground.

`describe` prints every feature with its bounds and size (the bridges built over crossings too, with their place among the destructibles, which command logs use), each sector's share of each terrain and its buildings, the sectors each one borders, which roads meet and where (and whether they form one network), the bridges and fords over each river, and the walk in meters from each entry to each sector's nearest cell and its rally point. The grid parts need a map without errors.

To grow or crop a map (meters, whole cells; negative crops), moving everything on it:

```
cargo run -p harness --release -- map resize maps-src/my-map.map.json --left 50 --top -20
```

Sector corners on a grown edge move out to it, so the new strip joins the sector already there; entries at an edge that moves move with it. Cropping clips areas, hills and sectors to the new edge and removes points, labels, buildings and bridges left wholly outside (it lists them). The editor's Resize… does the same and also moves the map's tracing images and missions; from the command line, check the missions afterwards (`harness mission check --all`).

`map.schema.json` is the format as a JSON Schema, generated from the compiler's types: `build:maps` writes it, `check:maps` fails when it's out of date, `harness map schema` writes it alone. The skill `.claude/skills/map-design` is the same workflow for Claude.

## The editor

```
npm run editor          # builds the wasm, then opens client/editor.html on the dev server
```

It opens `?map=<name>` if that's one of your maps, else the one you changed last, else asks for a new one. **The maps that ship with the game are hidden** (`content/shipped.json`, River town so far): the editor's file server won't list, read or write them, or a map's name that clashes with them. `harness` and the source file stay open to Claude for development.

**Save** (Ctrl+S) writes the file laid out as `harness map` writes it, then builds it for the game in the background (the status line says whether that worked). **Open…** lists your maps with their picture, last change and missions: open one, or *Duplicate*, *Rename* or *Delete* it (Delete names what goes: the source, its built files, its tracing images and its missions). **Save as…** (Ctrl+Shift+S) copies the open map, with its unsaved edits and (if asked) its missions, under a new name and opens the copy. **Test play** saves, waits for the build and opens the game on the map (`/?map=<name>`) with the starter mission (`content/missions/starter.json`): the attacker holds the sectors its entries are in, the defender deploys in the rest, every wave comes in at every entry, and the defender holds the sector of its home. When the file changes on disk (by hand, by Claude), the editor takes the new text as one undo step, or asks first if it has unsaved edits.

**Crash safety:** every edit is mirrored a second later to the browser's storage until it's saved; a tab closed with unsaved edits offers them back (*Restore* / *Discard*) when the map opens again, and says if the file changed on disk since. **Help** (? or the button) lists every tool, key and modifier; the status line shows the active tool's hint.

- **Views:** *Edit* (the look with every feature's outline and the selection's handles), *Sim grid* (each cell in its terrain's colour, tinted by sector), *Game preview* (the look alone, cut at the map's edge). Over any view: sector borders and names (the Sectors layer), *Problems* (outlined in red and amber), *Ids*, a *50 m grid*, *Routes* (the walk from each entry to each sector's rally point, with its length) and *Vehicles* (the cells a vehicle can't enter, as `content/movement.json` says).
- **The check runs on every edit** in a worker, with the same compiler as `harness map check`; the Problems list prints its lines, and a click on one shows the feature.
- **Tools** (the letter picks it; W, A, S, D, the wheel and right-drag move the view, Home fits it):
  - *Select* (V): click picks, Shift-click adds, drag moves; drag on empty ground (or on a sector not picked) for a box that picks what's wholly inside it (Alt: what it touches; Shift adds). On the picked feature drag a point, click a segment's middle to add a point, Alt-click a point to make it sharp, drag a road's edge to change its lanes, drag a rectangle's corner. Two or more picked get a frame: drag a corner to scale them (Shift keeps the aspect, Alt about the middle), the top handle to turn them (Shift: 15° steps); buildings and bridges stay square to the grid (turning moves only their middle). Ctrl+C copies, Ctrl+V pastes at the pointer with fresh ids (also into another map; sectors aren't copied). Delete removes the picked point or the selection, Ctrl+D duplicates, Esc clears.
  - *Road* (R), *Area* (F), *Hill* (H), *Line* (L), *Approach* (E): click points (Alt-click for a sharp one), double-click or Enter to finish, Backspace takes one back, Esc cancels. Areas and hills also close on their first point or draw freehand with a drag. A road started on another's end continues it; a click on a road's body puts a shared point there. An approach starts at an entry.
  - *Building* (B), *Bridge* (G): drag a rectangle on the cell grid. A click places a 10 × 8 m house, or, for a bridge, the one the compiler would build where the road under the click crosses water (to change by hand).
  - *Point* (P: entry, rally or staging), *Label* (T): click to place, drag to move.
  - *Split sector* (K): click a cut from one edge of a sector across to another; each piece keeps or gets a rally point. Pick two sectors to *Merge* them in the inspector.
  - *Measure* (M): drag for the distance, with rings at the weapons' ranges.
  - *Template* (I): move a tracing image, drag a corner to scale it (see below).
  - *Sight* (O): hold on a point to shade what an eye there sees, out to a unit's sight or a weapon's range (picked beside the tool), with the simulation's own shadowcasting and its hill bonus.
- **Layers:** each list can be hidden (then it can't be picked) or locked; areas and hills can be raised and lowered (a later one paints over an earlier one). The **inspector** edits the picked feature's fields (a road also its bridges' names and hp), or the map's name and elevation, and *Resize…* (four edges, the new bounds outlined on the map).
- **Tracing images (templates):** *Add image…* in Layers (or drop a PNG, JPEG or WebP on the map) puts it under the outlines, centred in view and as wide as the map; images larger than the GPU draws are made smaller first. Move it and scale it with the Template tool; *Scale by two points* asks for two clicks a known distance apart and their true distance. Opacity, width and angle are in the inspector; show, lock or remove it in Layers. They're kept in `templates/<map>/` beside the sources (a `templates.json` and the images), never read by the compiler or the game, and not in git (they're often someone else's and large). Hidden in the Game preview.
- **Missions:** the bar's *Map | Missions* switch shows the map read-only in the game's look with the open mission over it; see `content/README.md` (Missions).

## The format

Meters throughout, y down, north first. Every feature has an `id`, unique in the file, that problems refer to. Features the game shows or missions name (sectors, bridges, buildings, points) have a unique `name`.

```jsonc
{
  "format": 1, "name": "River town", "cellSize": 2,
  "size": { "width": 640, "height": 400 },          // whole cells, at most 1,536 a side
  "elevation": 100,                                 // the height of open ground, for contour labels
  "areas":     [ { "id": "a1", "kind": "forest", "smooth": true, "points": [[412, 250], …], "corners": [3] } ],
  "hills":     [ { "id": "h1", "height": 15, "smooth": true, "points": [ … ] } ],
  "lines":     [ { "id": "l1", "kind": "hedgerow", "width": 2, "points": [[129, 13], [129, 97]] } ],
  "roads":     [ { "id": "r1", "name": "Main road", "class": "secondary", "smooth": true, "points": [ … ] } ],
  "buildings": [ { "id": "b1", "name": "Inn", "rect": [344, 178, 10, 10] } ],
  "bridges":   [ { "id": "x1", "name": "Town bridge", "rect": [396, 196, 30, 10] } ],
  "sectors":   [ { "id": "s1", "name": "Old town", "points": [ … ] } ],
  "points":    [ { "id": "p1", "kind": "entry", "name": "Main road", "at": [638, 200] } ],
  "approaches":[ { "id": "ap1", "entry": "Main road", "points": [ … ] } ],
  "labels":    [ { "id": "t1", "kind": "place", "text": "RIVER TOWN", "at": [300, 120] } ]
}
```

- **Curves:** with `smooth`, a line or outline is a curve *through* its points; `corners` lists the points that stay sharp. Without it, straight segments.
- **Kinds come from `content/map-style.json`:** each area, line and road kind names the terrain it makes and how it looks. Areas: `forest`, `water`, `ford`, `open` (a clearing cut into what's below), and look-only kinds that make open ground: `field`, `grass`, `residential`, `sand`. Lines: `river` (water), `stream` (ford), `hedgerow` (forest). Road classes: `primary`, `secondary`, `minor`, `track` make road; a `path` is only drawn. A road's width comes from its class and `lanes`, or from `width`.
- **Paint order:** areas in list order (a later one wins), then hills (over open ground only), lines, roads (over open ground, forest and hill; never over water or a ford).
- **Bridges where roads cross water:** draw the road across the river. Where a road that makes ground runs over water, the compiler builds a bridge: square to the grid along the road's main direction, as wide as the road, as long as the water in each of its rows and then a cell further until both ends are on land (up to 200 m). It's named `<road> bridge` (` 2`, ` 3` for the road's later crossings; `Bridge 1`, … for an unnamed road) and has the style's hp; a road's `"bridges": [{ "name": …, "hp": … }]` sets them crossing by crossing. A ford gets no bridge, and a crossing a hand-drawn bridge already covers is left alone. Where none fits (the water runs to the map's edge), that's an error; a crossing more than 30° off the grid is a warning (cross straighter, or draw the bridge). The destructibles are the hand-drawn bridges, then the built ones in road order, then the buildings.
- **Cells:** a cell belongs to an outline when its center lies inside, and to a line or road when its center lies within half its width. A center exactly on a shared edge belongs to one of the two shapes, never both.
- **Buildings and bridges** are rectangles on the cell grid, not turned (`angle` 0). A building's `hp` and `capacity` come from its footprint unless given (`destructibles` in the style); a bridge's `hp` from `bridgeHp`. The terrain under them is what's left when they're destroyed: water under a bridge, ground under a building.
- **Points:** `entry` (where attackers come in), `rally` (each sector's rally point; shaken squads of the side holding it run there, and once the attacker has taken it, its waves arrive there) and `staging` (where the attacker gathers before a push out of the sector).
- **Hills** become `hill` cells and, in the look, contour lines up to their `height`.

## What gets checked

`harness map check` and `build` report every problem in one run, by list and feature (`error: bridges › "Ferry" (x1): has no water under it`). Errors stop a build; warnings don't.

- the format, the size, unique ids, unique names, known kinds and classes;
- shapes have enough points; corners are among them;
- areas and sectors at least 6 m wide, hills 20 m (warnings: cells no disc of that width covers, ignoring pointed ends);
- rivers at least 6 m wide, streams 4 m, roads 3 m, hedgerows 2 m (warnings);
- buildings and bridges on the 2 m grid, unturned, at least 4 m on their shorter side;
- sectors cover every cell exactly once; each sector is one connected piece; at most 62;
- a bridge has water under it, is longer than it is wide, and reaches walkable land at both short ends;
- no building stands on water or a ford; destructibles don't overlap;
- entries are inside the map, on walkable ground;
- every sector has exactly one rally point, inside the map, on ground that stays walkable for every unit (not water, a ford, a bridge or a building); at most one staging point, with the same checks;
- every sector can be reached on foot from an entry, with all bridges intact;
- a road's crossing where no bridge fits (error), or one far off the grid (warning).

Of these, the bridge, building, entry, rally, sector and reach checks are `sim::map::validate`, the same function the game runs on every map it loads.

On a map without errors come the **gameplay warnings** (`map_source::analysis::lint`; thresholds in `lint` in `content/map-style.json`, set from River town, which is clean):

- a river or lake with no bridge and no ford: nothing crosses it;
- roads in more than one network;
- a sector with less than `sectorCover` of cover (forest, hill, buildings);
- an entry less than `entryToRally` m on foot from another sector's rally point;
- a sector no vehicle (`vehicleClass` of `content/movement.json`) can reach from any entry.

## River town

`river-town.map.json`: 640 × 400 m. Attackers come from the east; the defender holds the west bank. Three bridges (North, Town, Mill), a ford south of Mill bridge, eight sectors, each with its rally point: the west bank's on open ground well back from the river, the east bank's near the entries (so a squad shaken east of the river runs back the way it came). Three staging points, one per east sector, where the enemy commander gathers a push: *Field edge* in the open opposite North crossing (in sight and MG range of the North bridge line), *Garage yard* among the houses opposite the Town bridge (in sight of its line), *Woods clearing* inside the forest opposite Mill bridge (hidden: that axis is the one where the radio report matters most).

The roads end straight at their bridges: the *Main road* (6 m) bends through Old town to the Town bridge and on to the east edge; *Farm lane* (4 m) curves from the Main road up to the North bridge; the *Mill road* (4 m) runs diagonally to the Mill bridge; *Church lane* (4 m) leaves Farm lane in North crossing, crosses West road and the Main road at the village and winds up Church hill: a lateral road for the defender's reserves, and a road into the rear for an attacker who took North crossing. On the east bank the *North road* and the *Forest track* (6 m) bend toward their bridges.

West road, one of the two sectors the player must keep, has a village where Church lane crosses the Main road (Smithy, Post office, Cottage, Schoolhouse, all garrisonable), an orchard north-west of it and a hedgerow (a line of trees 2 m wide) along the field's east side, open where the lane runs through: they break the long sight lines across the field. A small house stands behind the line at each bridge's west end (Toll house, Boathouse, Sluice house), clear of the sandbag lines the example defense builds there.

River town was drawn in Tiled until M11.3a, which traced its grid into these outlines and smoothed them. The bridges, the cells at their ends, the ford and its banks, the sectors, the destructibles and the points came out exactly as they were; elsewhere an edge moved by a cell at most.
