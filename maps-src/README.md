# Maps

Maps are drawn in [Tiled](https://www.mapeditor.org/) (1.10 or later; made with 1.12.2) and converted into `content/maps/<name>.json` by the importer:

```
npm run import:maps     # every .tmj in this folder → content/maps/<file name>.json
npm run check:maps      # fails if content/maps is out of date (part of npm run check)
```

The game only reads `content/maps/*.json`. Commit the `.tmj` and the imported `.json` together.

## Map settings

- **Map → Map Properties:** orientation *Orthogonal*, not *Infinite*, tile size **8 × 8 px**, **Tile Layer Format: CSV**.
- **Custom properties on the map:** `name` (string, shown in the game) and `cellSize` (float, meters per tile; River town uses 2).
- **Tileset:** `terrain.tsj`, the external JSON tileset in this folder. Don't embed it, and don't use a `.tsx`.
- **Save as `.tmj`** (JSON), not `.tmx`.
- **View → Snapping → Snap to Grid** while drawing destructibles.

## Layers

These four, with these names, and optionally `roads`. Any other layer is an error.

| Layer | Kind | What goes in it |
|---|---|---|
| `terrain` | tile layer | One terrain tile per cell, placed as is (not flipped or rotated). No empty cells. |
| `sectors` | object layer | Polygons or rectangles, each with a unique name and no class. Together they cover every cell exactly once (a cell belongs to the shape its center lies in). At most 62. |
| `destructibles` | object layer | Unrotated rectangles snapped to the grid. Class `bridge` with property `hp` (float), or class `building` with `hp` (float: what shells and bombs must take off it to bring it down, `structureDamage` in `abilities.json`) and `capacity` (int). Unique names. |
| `spawns` | object layer | Points of class `entry`: where attackers enter. Points of class `rally`: each sector's rally point, exactly one per sector (it belongs to the sector it lies in). Points of class `staging`: where the attacker gathers before a push out of the sector, at most one per sector (a sector without one gathers at its rally point). Unique names across all three. |
| `roads` (optional) | object layer | Polylines of class `road`, each with a unique name and a `width` property (float, meters). Draw them at any angle; a bend is more points (Tiled's polylines are straight segments). Unrotated, with every point inside the map. |

**Roads:** the importer paints every cell whose center lies within `width / 2` of a road's line as road, over open ground, forest and hill. Water and fords stay as they are: a road meets a river at a bridge, a destructible on top. The game draws each road as a smooth line over the terrain, so paint the ground under it as what it is beside the road (usually open): road tiles still work, for small maps without a `roads` layer, but they show as a staircase.

The terrain tiles (`terrain.png`, one 8 × 8 px tile each): open, road, forest, water, ford, hill. Each tile's `terrain` property names its kind.

Buildings and bridges are only rectangles in `destructibles`. Paint the terrain under them as what's left when they're destroyed: water under a bridge, ground under a building.

## What gets checked

The importer reports every problem in one run, by layer, object name, object ID and tile (the coordinates Tiled's status bar shows), and writes nothing if there is any. Besides the settings above, the map itself must make sense:

- each sector is one connected piece;
- a bridge has water under it, is longer than it is wide, and reaches walkable land at both short ends;
- no building stands on water or a ford; destructibles don't overlap;
- entries are inside the map, on walkable ground;
- every sector has exactly one rally point, inside the map, on ground that stays walkable for every unit (not water, a ford, a bridge or a building). Shaken squads of the side holding the sector run there, and once the attacker has taken it, its waves arrive there;
- a sector has at most one staging point, with the same checks as a rally point;
- every sector can be reached on foot from an entry, with all bridges intact.

These checks are `sim::map::validate`, the same function the game runs on every map it loads.

## River town

`river-town.tmj`: 320 × 200 tiles (640 × 400 m). Attackers come from the east; the defender holds the west bank. Three bridges (North, Town, Mill), a ford south of Mill bridge, eight sectors, each with its rally point: the west bank's on open ground well back from the river, the east bank's near the entries (so a squad shaken east of the river runs back the way it came). Three staging points, one per east sector, where the enemy commander gathers a push: *Field edge* in the open opposite North crossing (in sight and MG range of the North bridge line), *Garage yard* among the houses opposite the Town bridge (in sight of its line), *Woods clearing* inside the forest opposite Mill bridge (hidden: that axis is the one where the radio report matters most).

The roads (M11.2) are lines in the `roads` layer, each ending straight at its bridge: the *Main road* (6 m) bends through Old town to the Town bridge and on to the east edge; *Farm lane* (4 m) curves from the Main road up to the North bridge; the *Mill road* (4 m) runs diagonally to the Mill bridge; *Church lane* (4 m) leaves Farm lane in North crossing, crosses West road and the Main road at the village and winds up Church hill: a lateral road for the defender's reserves, and a road into the rear for an attacker who took North crossing. On the east bank the *North road* and the *Forest track* (6 m) bend toward their bridges.

West road, one of the two sectors the player must keep, has a village where Church lane crosses the Main road (Smithy, Post office, Cottage, Schoolhouse, all garrisonable), an orchard north-west of it and a hedgerow (a line of trees one cell wide) along the field's east side, open where the lane runs through: they break the long sight lines across the field. A small house stands behind the line at each bridge's west end (Toll house, Boathouse, Sluice house), clear of the sandbag lines the example defense builds there.
