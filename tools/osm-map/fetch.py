"""Downloads a map's OpenStreetMap extract from the Overpass API:

    python fetch.py <name>        # maps/<name>.overpass -> data/<name>.osm.json

The extract is large (Hochdorf: about 16 MB) and changes as OSM is edited, so it stays out of git;
the map source built from it is what's committed.
"""
import pathlib, sys, urllib.parse, urllib.request

name = sys.argv[1]
here = pathlib.Path(__file__).parent
query = (here / 'maps' / f'{name}.overpass').read_text(encoding='utf-8')
out = here / 'data' / f'{name}.osm.json'
out.parent.mkdir(exist_ok=True)
request = urllib.request.Request(
    'https://overpass-api.de/api/interpreter',
    data=urllib.parse.urlencode({'data': query}).encode(),
    headers={'User-Agent': 'zeroline-osm-map/1.0'},
)
with urllib.request.urlopen(request, timeout=300) as response:
    out.write_bytes(response.read())
print(f'{out} ({out.stat().st_size / 1e6:.1f} MB)')
