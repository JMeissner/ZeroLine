# Maps from OpenStreetMap

`osm_map.py` turns an OpenStreetMap extract into a map source (`maps-src/<name>.map.json`). The large M13 maps are made this way. The roads, field tracks, woods, meadows, hedges, streams and buildings come from OSM. What OSM doesn't know comes from `maps/<name>.hand.json`.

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

Regenerating overwrites the map source. Edits made in the editor since then are lost, so put lasting changes in the hand file. OSM keeps changing and the extract stays out of git, so a later download can give a slightly different map. The committed map source is the reference.

## What the generator does

- **Window and scale:** `anchor` (lat, lon) is the origin and `origin` is the real offset of the map's top-left corner from it, in meters. `scale` is real meters per game meter. With `turn: 180`, real north is at the bottom and real east at the left. Hochdorf uses that so it lies in the west and the attack comes from the east.
- **Lenses:** each `[place, radius in real meters, k]` enlarges a village by `k` around its OSM place node, fading out smoothly beyond the radius. The map is shrunk about 3:1 overall, but villages only about 2:1, so houses stay at least 4 m wide and streets stay apart.
- **Areas:** forest and scrub become `forest`, farmland `field`, meadows and orchards `grass`, built-up land `residential`. Each kind is merged into one shape, anything narrower than 6 m is removed, and the holes in forests become `open` clearings.
- **Water:** the streams named in `water` become a `river` (a barrier) or a `stream` (fordable). `fords` cut a river at the given points. Where a road crosses a stream, a short stretch of the stream becomes river so the compiler builds a bridge there (vehicles can't cross a ford). Where a road crosses a river, a bridge is built and the road is straightened so it crosses square to the grid. A track crossing a river gets a ford instead. Roads that run along water are pushed clear of it.
- **Roads:** primary roads stay `primary`; secondary and tertiary become `secondary`; residential and unclassified streets become one-lane `minor`; paved (grade 1) farm tracks become `track`. Other tracks longer than 200 m become look-only `path`. Only the largest connected network is kept, and `prune.py` removes what the compiler still finds cut off.
- **Buildings:** buildings of at least `minBuildingArea` m² (real) get a rectangle on the 2 m grid, at least 4 m on a side. A diagonal house gets a square of the same area. Larger buildings are placed first; one that overlaps a road, water, another building or a point is shrunk or dropped. Each is named after the nearest of `buildingPlaces` (`Riet 12`). `placeShort` shortens a place name for that.
- **By hand:** `sectors`, `points` (entries, rally and staging points), `hills` (OSM has no elevation), `labels`, `bridgeRename` (name and hp per built bridge) and `areas` (extra shapes painted last).

## Attribution

The data is © OpenStreetMap contributors, under the Open Database License (ODbL). A map made from it is a derived database: credit OpenStreetMap wherever the map is shown or shipped (see https://www.openstreetmap.org/copyright).
