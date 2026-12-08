---
name: map-design
description: Make or change a ZeroLine map from its vector source (maps-src/<name>.map.json) with the `harness map` commands - new, check, describe, preview, resize, build - and try it in a battle. Use when asked to design, draw, extend, resize or fix a map, or to place roads, rivers, forests, hills, houses, bridges, sectors or entry points.
---

# Designing a map

A map is one file, `maps-src/<name>.map.json`, edited as text. Everything the game reads is built from it. The format is in `maps-src/README.md` and, field by field, in `maps-src/map.schema.json`.

Run every command from the repository root (`export PATH="$HOME/.cargo/bin:$PATH"` first in Git Bash). `H` below is `cargo run -q -p harness --release --`.

## The loop

1. **Start:** `H map new my-map --size 640x400` writes `maps-src/my-map.map.json`: one sector over the whole map, an entry on the east edge, a rally point in the middle. It builds as it is.
2. **Draw** by editing the file: areas, hills, lines, roads, buildings, bridges; then split the map into sectors and place the points. Keep ids unique (`a1`, `r3`, …).
3. **Check:** `H map check maps-src/my-map.map.json` prints every problem by list and feature (`error: bridges › "Ferry" (x1): has no water under it`). Fix errors; read warnings: thin shapes (with their spot), and on a map without errors the gameplay warnings (water nothing crosses, roads in separate networks, a sector without cover, an entry a short walk from another sector's rally point, a sector no vehicle can reach). Thresholds are `lint` in `content/map-style.json`.
4. **Look:** `H map preview maps-src/my-map.map.json --out <scratchpad>/my-map.png --ids`, then read the PNG.
   - `--view game` (default) is the game's look; `--view grid` is each cell as the simulation sees it; `--view sectors` adds sector borders, names, entries, rally and staging points.
   - `--ids` adds every feature's id and a labelled 50 m grid: read coordinates off it.
   - `--crop x,y,w,h` (meters) and `--scale n` (px per meter) zoom into a spot.
5. **Read:** `H map describe maps-src/my-map.map.json` lists features with bounds and sizes, each sector's terrain share and neighbours, which roads meet, the bridges and fords over each river, and the walk from each entry to each sector (nearest cell / rally point). Use it to check what a picture can't: a river with no crossing, a road network in two pieces, a sector far off every path.
6. Repeat 2–5. Then **build:** `npm run build:maps` writes `content/maps/<name>.json`, `.drawing.json` and `.svg` (and the schema). Commit the source and the built files together; never edit built files. To rename or delete a map, move or remove its built files too: `check:maps` fails on a built map whose source is gone.
7. **Resize** if it's too small or too big: `H map resize maps-src/my-map.map.json --left 50 --bottom -20` (meters, whole cells; negative crops). Everything moves with the map; it lists what was cut or removed. Its missions don't move from the command line: `H mission check --all` afterwards.

If the editor is open (`npm run editor`), it reloads the file whenever it changes on disk, so the user watches your edits land.

## Rules that matter

- Meters, y down, `[x, y]`. Size: a whole number of 2 m cells, at most 1,536 a side.
- `smooth: true` makes a curve *through* the points; `corners: [i, …]` keeps those points sharp. Consecutive points at least 2 m apart.
- Kinds come from `content/map-style.json`. Areas: `forest`, `water`, `ford`, `open` (a clearing), and look-only `field`, `grass`, `residential`, `sand`. Lines: `river` (water), `stream` (ford), `hedgerow` (forest). Roads: `primary`, `secondary`, `minor`, `track`, and look-only `path`; width from class and `lanes`, or `width`.
- Paint order: areas in list order (later wins), hills, lines, roads. Roads never paint over water or a ford.
- **Draw the road across the river:** where a road runs over water the compiler builds the bridge (square to the grid, as wide as the road, land at both ends), named `<road> bridge` (` 2` for its next crossing). Set names and hp per crossing with the road's `"bridges": [{ "name": "Stone bridge", "hp": 300 }]`. Cross close to square: over 30° off the grid is a warning. A ford needs no bridge. Draw a bridge by hand only to change its rectangle; then the road may stop at it.
- The **maps that ship** (`content/shipped.json`: River town) are hidden from the editor; you edit them here, as files.
- Minimum sizes: areas and sectors 6 m wide, hills 20 m, rivers 6 m, roads 3 m, hedgerows 2 m; buildings 4 × 4 m; bridges 4 m wide.
- Buildings and hand-drawn bridges: `rect: [x, y, w, h]` on the 2 m grid, unturned. A bridge needs water under it, must be longer than wide, and reach walkable land at both short ends: span the river plus a cell on each bank.
- Sectors cover every cell exactly once, each in one piece. Each has exactly one rally point (on ground that stays walkable: not water, a ford, a bridge or a building) and at most one staging point. Every sector must be reachable on foot from an entry.
- **Air entries** (`points` of kind `airEntry`, plan M15): where a side's planes fly in from, on the map's edge (a warning otherwise), each name once. A mission lists the ones each side flies from (`abilities.<side>.airEntries`); give each side one on its own edge.
- Names are what missions use: sector names for territory and deploy zones, entry names for waves, air entry names for planes, building indices for garrison orders.

## Try it in a battle

For a mission to play and tune, see the skill `mission-design` (`harness mission new my-map hold`). For a quick fight, build the map and write a small debug mission (`content/debug/my-map-test.json`). It names sectors for territory and places both sides:

```json
{
  "player": "defender",
  "home": { "defender": { "x": 100, "y": 200 }, "attacker": { "x": 600, "y": 200 } },
  "territory": { "defender": ["Old town"], "attacker": ["East fields"] },
  "start": { "kind": "assault", "squads": [
    { "unit": "rifle_squad", "side": "defender", "at": { "x": 300, "y": 200 }, "count": 6 },
    { "unit": "rifle_squad", "side": "attacker", "at": { "x": 600, "y": 200 }, "count": 12,
      "order": { "kind": "assault", "to": { "x": 300, "y": 200 } } }
  ] }
}
```

```
H battle --content content --map content/maps/my-map.json --mission content/debug/my-map-test.json --seeds 1..10 --seconds 300
```

A prep mission with waves names entries instead (`"attack": { "waves": [ { "groups": [ { "unit": "rifle_squad", "count": 6, "from": "East edge" } ] } ] }`, `"start": { "kind": "prep", "deploy": ["Old town"], … }`); see `content/missions/river-town.json`.

To play it without writing a mission: build it and open the game at `/?map=my-map` (what the editor's **Test play** does). The game makes the starter mission from `content/missions/starter.json`: the attacker holds the sectors its entries are in, the defender deploys in the rest and holds the sector of its home, and every wave comes in at every entry.
