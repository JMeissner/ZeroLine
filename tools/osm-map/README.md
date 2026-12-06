# Maps from OpenStreetMap

`osm_map.py` turns an OpenStreetMap extract into a map source (`maps-src/<name>.map.json`). The large M13 maps, Hochdorf and Linthal, are made this way. The roads, field tracks, woods, meadows, hedges, streams and buildings come from OSM. What OSM doesn't know comes from `maps/<name>.hand.json`.

## Making or remaking a map

From the repository root, in Git Bash (on macOS or Linux the venv's Python is `.venv/bin/python`):

```
python -m venv tools/osm-map/.venv
tools/osm-map/.venv/Scripts/python -m pip install -r tools/osm-map/requirements.txt

python tools/osm-map/fetch.py hochdorf                     # maps/hochdorf.overpass -> data/hochdorf.osm.json
tools/osm-map/.venv/Scripts/python -P tools/osm-map/osm_map.py \
  tools/osm-map/data/hochdorf.osm.json tools/osm-map/maps/hochdorf.hand.json maps-src/hochdorf.map.json
python tools/osm-map/prune.py maps-src/hochdorf.map.json  # drops road pieces cut off from the network; ends with the map check
npm run build:maps
```

Linthal is the same with `linthal` for `hochdorf`. Its hand file draws the valley's slopes (`valley`); its sectors are strips across the valley, each split along the Linth and the edges of the valley floor, kept in the hand file as plain polygons.

Regenerating overwrites the map source. Edits made in the editor since then are lost, so put lasting changes in the hand file. OSM keeps changing and the extract stays out of git, so a later download can give a slightly different map. The committed map source is the reference.

## What the generator does

- **Window and scale:** `anchor` (lat, lon) is the origin and `origin` is the real offset of the map's top-left corner from it, in meters, after the turn. `scale` is real meters per game meter. `turn` turns the real ground clockwise, in degrees. With `turn: 180`, real north is at the bottom and real east at the left: Hochdorf uses that so it lies in the west and the attack comes from the east. Linthal uses `turn: 30.68` and `scale: 4.214` (2,048 m across), so the Linth valley runs diagonally from Linthal (bottom left) to Hätzingen (top right), as on the map it was traced from.
- **Lenses:** each `[place, radius in real meters, k]` enlarges a village by `k` around its OSM place node, fading out smoothly beyond the radius. The map is shrunk about 3:1 overall, but villages only about 2:1, so houses stay at least 4 m wide and streets stay apart.
- **Areas:** forest and scrub become `forest`, farmland `field`, meadows and orchards `grass`, built-up land `residential`. Each kind is merged into one shape, anything narrower than 6 m is removed, and the holes in forests become `open` clearings.
- **Water:** the streams named in `water` become a `river` (a barrier) or a `stream` (fordable). `fords` cut a river at the given points. Where a road crosses a stream, a short stretch of the stream becomes river so the compiler builds a bridge there (vehicles can't cross a ford). Where a road crosses a river, a bridge is built and the road is straightened so it crosses square to the grid. A track crossing a river gets a ford instead. Roads that run along water are pushed clear of it.
- **Roads:** primary roads stay `primary`; secondary and tertiary become `secondary`; residential and unclassified streets become one-lane `minor`; paved (grade 1) farm tracks become `track`. Other tracks longer than 200 m become look-only `path`. Only the largest connected network is kept, and `prune.py` removes what the compiler still finds cut off.
- **Buildings:** buildings of at least `minBuildingArea` m² (real) get a rectangle on the 2 m grid, at least 4 m on a side. A diagonal house gets a square of the same area. Larger buildings are placed first; one that overlaps a road, water, another building or a point is shrunk or dropped. Each is named after the nearest of `buildingPlaces` (`Riet 12`). `placeShort` shortens a place name for that.
- **Slopes:** OSM has no elevation. `valley` raises everything outside a valley floor: `floor` is its outline (game meters) and each of `tiers` is a hill on both sides of it, `[from, height]` for everything at least `from` m off the floor, or `[from, to, height]` for a band (a steeper shoulder near the floor). Tiers stack. They're drawn `beyond` m past the map's edge so the ground keeps rising off it, and inside the map cut back where they'd meet its edge in a sliver; they're drawn as plain polygons (dense already), not curves. The floor must leave the map somewhere (outside the map it may be any shape): a floor closed on every side would make each tier a ring, and a hill has no holes. Linthal's floor ends just past Oberdorf, so the slopes close the valley there, and opens out past Hätzingen. Each hill's contour lines rise over its whole depth, so the big tiers cost time in every build: Linthal keeps four.
- **At the edge:** a road piece that crosses water too near the map's edge for a bridge is left out, and so is water that only grazes the edge (nothing could cross it).
- **By hand:** `sectors`, `points` (entries, rally and staging points), `hills` (OSM has no elevation), `labels`, `bridgeRename` (name and hp per built bridge), `areas` (extra shapes painted last) and `joins` (short roads where OSM leaves a gap, such as a gallery on the Klausen road, or to land a bridge on a bank with no road).

## Attribution

The data is © OpenStreetMap contributors, under the Open Database License (ODbL). A map made from it is a derived database: credit OpenStreetMap wherever the map is shown or shipped (see https://www.openstreetmap.org/copyright).
