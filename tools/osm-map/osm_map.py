"""A ZeroLine map source from OpenStreetMap data (see README.md):

    python osm_map.py <osm.json> <name>.hand.json <out>.map.json

Real ground, turned (`turn`: 0 or 180 degrees) and shrunk (`scale` real meters per game meter),
with each village enlarged again by a lens (`lenses`) so streets and houses keep a playable size.
The hand file holds what OSM doesn't know: the window, sectors, points, hills, fords, bridge names.
"""
import json, math, sys, collections

OSM, HAND, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
d = json.load(open(OSM, encoding='utf-8'))
hand = json.load(open(HAND, encoding='utf-8'))

W, H = hand['size']
S = hand['scale']                      # real meters per game meter
LAT0, LON0 = hand['anchor']            # the real point the window is measured from
KY = 111200.0                          # meters per degree of latitude
KX = KY * math.cos(math.radians(LAT0)) # meters per degree of longitude here
XMIN, YMIN = hand['origin']            # real meters (game orientation) at the map's top-left
TURN = hand.get('turn', 0)             # degrees clockwise; 180: real north is at the bottom, real east at the left
COS, SIN = math.cos(math.radians(TURN)), math.sin(math.radians(TURN))

def real(lat, lon):
    """Real meters from the anchor, along the game's axes (x right, y down)."""
    if TURN == 180:
        return (LON0 - lon) * KX, (lat - LAT0) * KY
    x, y = (lon - LON0) * KX, (LAT0 - lat) * KY
    if TURN == 0:
        return x, y
    return x * COS - y * SIN, x * SIN + y * COS

PLACES = {}
for e in d['elements']:
    t = e.get('tags', {})
    if e['type'] == 'node' and t.get('place') and t.get('name'):
        PLACES[t['name']] = real(e['lat'], e['lon'])

LENSES = []   # (cx, cy, r, k) in game meters before the lens
for name, r_real, k in hand['lenses']:
    x, y = PLACES[name]
    LENSES.append(((x - XMIN) / S, (y - YMIN) / S, r_real / S, k))

def lens(x, y):
    dx = dy = 0.0
    for cx, cy, r, k in LENSES:
        vx, vy = x - cx, y - cy
        rho = math.hypot(vx, vy)
        if rho < 1e-9:
            continue
        if rho <= r:
            m = (k - 1)
        else:
            m = (k - 1) * r / rho * math.exp(-(rho - r) / (1.6 * r))
        dx += vx * m
        dy += vy * m
    return x + dx, y + dy

def game(lat, lon):
    x, y = real(lat, lon)
    return lens((x - XMIN) / S, (y - YMIN) / S)

def place_game(name):
    x, y = PLACES[name]
    return lens((x - XMIN) / S, (y - YMIN) / S)

# ---------- geometry ----------
def dp(pts, tol):
    if len(pts) < 3:
        return pts
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        a, b = stack.pop()
        ax, ay = pts[a]; bx, by = pts[b]
        L = math.hypot(bx - ax, by - ay)
        best, bi = -1, -1
        for i in range(a + 1, b):
            px, py = pts[i]
            if L < 1e-6:
                dd = math.hypot(px - ax, py - ay)
            else:
                dd = abs((bx - ax) * (ay - py) - (ax - px) * (by - ay)) / L
            if dd > best:
                best, bi = dd, i
        if best > tol:
            keep[bi] = True
            stack += [(a, bi), (bi, b)]
    return [p for p, k in zip(pts, keep) if k]

def spaced(pts, gap=2.2, closed=False):
    out = [pts[0]]
    for p in pts[1:]:
        if math.dist(p, out[-1]) >= gap:
            out.append(p)
    if closed:
        while len(out) > 2 and math.dist(out[0], out[-1]) < gap:
            out.pop()
    elif len(out) > 1 and math.dist(out[-1], pts[-1]) > 0 and out[-1] != pts[-1]:
        if math.dist(out[-1], pts[-1]) < gap:
            out[-1] = pts[-1]
        else:
            out.append(pts[-1])
    return out

def clip_poly(pts, x0=0, y0=0, x1=None, y1=None):
    x1 = W if x1 is None else x1
    y1 = H if y1 is None else y1
    def clip(poly, inside, cut):
        out = []
        for i in range(len(poly)):
            a, b = poly[i - 1], poly[i]
            ia, ib = inside(a), inside(b)
            if ib:
                if not ia:
                    out.append(cut(a, b))
                out.append(b)
            elif ia:
                out.append(cut(a, b))
        return out
    def cx(xc):
        return lambda a, b: (xc, a[1] + (b[1] - a[1]) * (xc - a[0]) / (b[0] - a[0]))
    def cy(yc):
        return lambda a, b: (a[0] + (b[0] - a[0]) * (yc - a[1]) / (b[1] - a[1]), yc)
    p = pts
    for inside, cut in [(lambda q: q[0] >= x0, cx(x0)), (lambda q: q[0] <= x1, cx(x1)),
                        (lambda q: q[1] >= y0, cy(y0)), (lambda q: q[1] <= y1, cy(y1))]:
        if not p:
            return []
        p = clip(p, inside, cut)
    return p

def clip_line(pts):
    """Pieces of a polyline inside the map."""
    pieces, cur = [], []
    def ins(p):
        return 0 <= p[0] <= W and 0 <= p[1] <= H
    def cut(a, b):  # the point where a->b crosses the border (a inside, b outside or reverse)
        lo, hi = 0.0, 1.0
        for _ in range(40):
            m = (lo + hi) / 2
            q = (a[0] + (b[0] - a[0]) * m, a[1] + (b[1] - a[1]) * m)
            if ins(q) == ins(a):
                lo = m
            else:
                hi = m
        q = (a[0] + (b[0] - a[0]) * lo, a[1] + (b[1] - a[1]) * lo)
        return (min(max(q[0], 0), W), min(max(q[1], 0), H))
    for i, p in enumerate(pts):
        if ins(p):
            if not cur and i > 0:
                cur.append(cut(p, pts[i - 1]))
            cur.append(p)
        else:
            if cur:
                cur.append(cut(pts[i - 1], p))
                pieces.append(cur)
                cur = []
    if cur:
        pieces.append(cur)
    return [c for c in pieces if len(c) >= 2]

def area(poly):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))) / 2

def rnd(p):
    return [round(p[0], 1), round(p[1], 1)]

# ---------- rings from ways and relations ----------
def join_rings(segs):
    """Joins open member ways end to end into closed rings."""
    segs = [list(s) for s in segs if len(s) >= 2]
    rings = []
    while segs:
        ring = segs.pop()
        changed = True
        while changed and ring[0] != ring[-1]:
            changed = False
            for i, s in enumerate(segs):
                if s[0] == ring[-1]:
                    ring += s[1:]
                elif s[-1] == ring[-1]:
                    ring += s[-2::-1]
                elif s[-1] == ring[0]:
                    ring = s[:-1] + ring
                elif s[0] == ring[0]:
                    ring = s[:0:-1] + ring
                else:
                    continue
                segs.pop(i)
                changed = True
                break
        if len(ring) >= 4:
            rings.append(ring)
    return rings

def polys_of(e):
    """(outer rings, inner rings) as lists of (lat, lon)."""
    if e['type'] == 'way' and 'geometry' in e:
        g = [(p['lat'], p['lon']) for p in e['geometry']]
        return ([g], []) if len(g) >= 4 and g[0] == g[-1] else ([], [])
    if e['type'] == 'relation':
        outer = [[(p['lat'], p['lon']) for p in m['geometry']] for m in e.get('members', []) if m.get('role') == 'outer' and 'geometry' in m]
        inner = [[(p['lat'], p['lon']) for p in m['geometry']] for m in e.get('members', []) if m.get('role') == 'inner' and 'geometry' in m]
        return join_rings(outer), join_rings(inner)
    return [], []

def game_ring(ring, tol=1.5, min_area=150):
    pts = [game(lat, lon) for lat, lon in ring[:-1]]
    pts = clip_poly(pts)
    if len(pts) < 3:
        return None
    pts = dp(pts + [pts[0]], tol)[:-1]
    pts = spaced(pts, 2.2, closed=True)
    if len(pts) < 3 or area(pts) < min_area:
        return None
    return [rnd(p) for p in pts]

# ---------- areas ----------
LOOK = {'farmland': 'field', 'vineyard': 'field', 'meadow': 'grass', 'grass': 'grass', 'orchard': 'grass',
        'allotments': 'grass', 'cemetery': 'grass', 'village_green': 'grass', 'recreation_ground': 'grass',
        'residential': 'residential', 'farmyard': 'residential', 'industrial': 'residential',
        'commercial': 'residential', 'retail': 'residential', 'greenhouse_horticulture': 'field',
        'plant_nursery': 'grass', 'grassland': 'grass', 'heath': 'grass'}
looks, woods, clearings = [], [], []
for e in d['elements']:
    t = e.get('tags', {})
    kind = None
    if t.get('landuse') == 'forest' or t.get('natural') == 'wood':
        kind = 'forest'
    elif t.get('natural') == 'scrub':
        kind = 'scrub'
    elif t.get('landuse') in LOOK:
        kind = LOOK[t['landuse']]
    elif t.get('natural') in LOOK:
        kind = LOOK[t['natural']]
    if not kind:
        continue
    outers, inners = polys_of(e)
    for r in outers:
        g = game_ring(r, 1.5 if kind in ('forest', 'scrub') else 2.5, 400 if kind == 'scrub' else 150)
        if not g:
            continue
        if kind in ('forest', 'scrub'):
            woods.append((area(g), g))
        else:
            looks.append((kind, g))
    if kind in ('forest', 'scrub'):
        for r in inners:
            g = game_ring(r, 1.5, 300)
            if g:
                clearings.append(g)

from shapely.geometry import Polygon, MultiPolygon, box
from shapely.ops import unary_union

def to_poly(g):
    try:
        P = Polygon(g)
        return P if P.is_valid else P.buffer(0)
    except Exception:
        return None

def game_poly(outer, inners):
    o = [game(la, lo) for la, lo in outer]
    holes = [[game(la, lo) for la, lo in r] for r in inners]
    try:
        P = Polygon(o, holes)
    except Exception:
        return None
    return P if P.is_valid else P.buffer(0)

groups = collections.defaultdict(list)
for e in d['elements']:
    t = e.get('tags', {})
    kind = None
    if t.get('landuse') == 'forest' or t.get('natural') in ('wood', 'scrub'):
        kind = 'forest'
    elif t.get('landuse') in LOOK:
        kind = LOOK[t['landuse']]
    elif t.get('natural') in LOOK:
        kind = LOOK[t['natural']]
    if not kind:
        continue
    outers, inners = polys_of(e)
    for r in outers:
        P = game_poly(r, inners if e['type'] == 'relation' else [])
        if P is not None and not P.is_empty:
            groups[kind].append(P)

MAP = box(0, 0, W, H)
OPEN = 3.6   # half the narrowest allowed width, and a little

def clean(geom, min_area):
    g = geom.intersection(MAP).buffer(-OPEN, join_style=2).buffer(OPEN, join_style=1, quad_segs=3)
    g = g.intersection(MAP)
    parts = list(g.geoms) if hasattr(g, 'geoms') else [g]
    return [q for q in parts if isinstance(q, Polygon) and q.area >= min_area]

def ring_pts(ring, tol):
    q = Polygon(ring).simplify(tol)
    q = q.buffer(-OPEN, join_style=2).buffer(OPEN, join_style=1, quad_segs=3).intersection(MAP)
    parts = list(q.geoms) if hasattr(q, 'geoms') else [q]
    parts = [x for x in parts if isinstance(x, Polygon) and not x.is_empty]
    if not parts:
        return None
    ring = max(parts, key=lambda x: x.area).exterior
    pts = list(ring.simplify(0.4).coords)[:-1]
    pts = [(min(max(x, 0), W), min(max(y, 0), H)) for x, y in pts]
    pts = spaced(pts, 2.2, closed=True)
    return [rnd(q) for q in pts] if len(pts) >= 3 else None

areas = []
def add_area(kind, pts):
    areas.append({'id': f'a{len(areas) + 1}', 'kind': kind, 'points': pts})

clearing_polys = []
for kind, min_area, tol in [('field', 400, 2.0), ('grass', 300, 1.5), ('residential', 300, 1.5), ('forest', 250, 1.2)]:
    if not groups[kind]:
        continue
    for q in clean(unary_union(groups[kind]), min_area):
        pts = ring_pts(q.exterior, tol)
        if pts:
            add_area(kind, pts)
        if kind == 'forest':
            for hole in q.interiors:
                h = Polygon(hole)
                for hq in clean(h, 200):
                    clearing_polys.append(hq)
for q in clearing_polys:
    pts = ring_pts(q.exterior, 1.2)
    if pts:
        add_area('open', pts)
for a in hand.get('areas', []):
    add_area(a['kind'], a['points'])

# ---------- water ----------
lines = []
centres_early = {n: place_game(n) for n in PLACES}
def add_line(kind, pts, width, name=None):
    o = {'id': f'l{len(lines) + 1}', 'kind': kind, 'width': width, 'points': pts}
    if name:
        o['name'] = name
    lines.append(o)

water_ways = collections.defaultdict(list)
for e in d['elements']:
    t = e.get('tags', {})
    if e['type'] == 'way' and t.get('waterway') in ('stream', 'river') and t.get('name') in hand['water']:
        water_ways[t['name']].append([(p['lat'], p['lon']) for p in e['geometry']])

def chain(ways):
    """Joins ways that meet end to start into long lines."""
    ways = [list(w) for w in ways]
    out = []
    while ways:
        cur = ways.pop()
        grown = True
        while grown:
            grown = False
            for i, w in enumerate(ways):
                if w[0] == cur[-1]:
                    cur += w[1:]
                elif w[-1] == cur[0]:
                    cur = w[:-1] + cur
                else:
                    continue
                ways.pop(i)
                grown = True
                break
        out.append(cur)
    return out

river_lines = []   # (kind, width, pts) for the building and crossing checks
for name, spec in hand['water'].items():
    for w in chain(water_ways[name]):
        pts = [game(la, lo) for la, lo in w]
        for piece in clip_line(pts):
            piece = spaced(dp(piece, 1.0), 3.0)
            if len(piece) < 2 or sum(math.dist(a, b) for a, b in zip(piece, piece[1:])) < 30:
                continue
            if all(min(p[0], p[1], W - p[0], H - p[1]) < 20 for p in piece):
                continue  # grazing the map's edge: nothing could cross it
            river_lines.append((spec['kind'], spec['width'], piece, name))

AUTO_FORDS = []
# fords: a river is cut where a ford is listed and a stream carries it over
def split_at_fords(kind, width, pts, name):
    fords = [f for f in hand.get('fords', []) + AUTO_FORDS if f['water'] == name]
    if kind != 'river' or not fords:
        return [(kind, pts)]
    # walk along the line, cutting out a stretch of ford['length'] around each ford point
    dense_pts = []
    for a, b in zip(pts, pts[1:]):
        n = max(1, int(math.dist(a, b) / 1.0))
        dense_pts += [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(n)]
    dense_pts.append(pts[-1])
    tag = ['river'] * len(dense_pts)
    for f in fords:
        i0 = min(range(len(dense_pts)), key=lambda i: math.dist(dense_pts[i], f['at']))
        if math.dist(dense_pts[i0], f['at']) > 30:
            continue
        half = int(f['length'] / 2)
        for i in range(max(0, i0 - half), min(len(dense_pts), i0 + half + 1)):
            tag[i] = 'stream'
    out = []
    start = 0
    for i in range(1, len(dense_pts) + 1):
        if i == len(dense_pts) or tag[i] != tag[start]:
            seg = dense_pts[max(0, start - (6 if tag[start] == 'stream' else 0)):min(len(dense_pts), i + (6 if tag[start] == 'stream' else 0))]
            seg = spaced(dp(seg, 0.8), 3.0)
            if len(seg) >= 2:
                out.append((tag[start], seg))
            start = i
    # streams first so the river paints over their overlapping ends
    return sorted(out, key=lambda kp: kp[0] != 'stream')

# ---------- roads ----------
CLASS = {'primary': 'primary', 'trunk': 'primary', 'secondary': 'secondary', 'tertiary': 'secondary',
         'residential': 'minor', 'unclassified': 'minor', 'living_street': 'minor', 'pedestrian': 'minor'}
WIDTH = {'primary': 6.0, 'secondary': 6.0, 'minor': 3.5, 'track': 3.0, 'path': 1.5}
road_ways = []
for e in d['elements']:
    t = e.get('tags', {})
    hw = t.get('highway')
    if e['type'] != 'way' or not hw or 'geometry' not in e:
        continue
    cls = CLASS.get(hw)
    if hw == 'track':
        cls = 'track' if t.get('tracktype') == 'grade1' else 'path'
    if not cls:
        continue
    nodes = e.get('nodes', [])
    geo = [(p['lat'], p['lon']) for p in e['geometry']]
    road_ways.append({'osm': e['id'], 'cls': cls, 'name': t.get('name') or t.get('ref'), 'nodes': nodes, 'geo': geo,
                      'hw': hw})

# drop short field tracks
def real_len(geo):
    return sum(math.dist(real(*a), real(*b)) for a, b in zip(geo, geo[1:]))
road_ways = [r for r in road_ways if r['cls'] != 'path' or real_len(r['geo']) > 200]

# cut each way into map pieces, keeping node ids for joins
pieces = []
for r in road_ways:
    pts = [game(la, lo) for la, lo in r['geo']]
    inside = [0 <= p[0] <= W and 0 <= p[1] <= H for p in pts]
    cur = []
    for i, p in enumerate(pts):
        if inside[i]:
            cur.append(i)
        else:
            if len(cur) >= 1:
                pieces.append((r, cur, i))   # leaves the map after cur[-1], at i
            cur = []
    if cur:
        pieces.append((r, cur, None))

# connectivity by shared OSM nodes
parent = {}
def find(a):
    while parent.setdefault(a, a) != a:
        parent[a] = parent[parent[a]]
        a = parent[a]
    return a
def union(a, b):
    parent[find(a)] = find(b)
for k, (r, idx, _) in enumerate(pieces):
    for i in idx:
        union(('p', k), ('n', r['nodes'][i]))
size = collections.Counter(find(('p', k)) for k in range(len(pieces)))
main = size.most_common(1)[0][0]

roads = []
for k, (r, idx, out_at) in enumerate(pieces):
    if find(('p', k)) != main:
        continue
    pts = [game(*r['geo'][i]) for i in idx]
    # extend to the map's edge where the way leaves it, or came in
    if idx[0] > 0:
        a = game(*r['geo'][idx[0] - 1])
        pts.insert(0, clip_line([a, pts[0]])[0][0] if clip_line([a, pts[0]]) else pts[0])
    if out_at is not None:
        b = game(*r['geo'][out_at])
        c = clip_line([pts[-1], b])
        if c:
            pts.append(c[0][-1])
    if len(pts) < 2:
        continue
    pts = spaced(dp(pts, 0.6), 2.2)
    if len(pts) < 2 or sum(math.dist(a, b) for a, b in zip(pts, pts[1:])) < 4:
        continue
    o = {'id': '', 'class': r['cls'], 'points': [rnd(p) for p in pts], 'osm': r['osm']}
    if r['name'] and r['cls'] in ('primary', 'secondary'):
        o['name'] = r['name']
    if r['cls'] == 'minor':
        o['lanes'] = 1
    roads.append(o)

# names must not repeat in a way that clashes bridges: number repeats
seen = collections.Counter()
for o in roads:
    if 'name' in o:
        seen[o['name']] += 1
count = collections.Counter()
for o in roads:
    if 'name' in o and seen[o['name']] > 1:
        count[o['name']] += 1
        o['name'] = f"{o['name']} {count[o['name']]}" if count[o['name']] > 1 else o['name']
for b in hand.get('bridges', []):
    for o in roads:
        if o['osm'] == b['osm']:
            o['bridges'] = b['names']
# by hand: short links where OSM leaves a gap (a gallery, a tunnel)
for j in hand.get('joins', []):
    roads.append({'id': '', 'class': j['class'], 'points': j['points'], 'osm': 0})
cls_rank = {'path': 0, 'track': 1, 'minor': 2, 'secondary': 3, 'primary': 4}
roads.sort(key=lambda o: cls_rank[o['class']])
for i, o in enumerate(roads):
    o['id'] = f'r{i + 1}'


# ---------- where roads meet water ----------
WGRID = 25.0
def segs_of(pts):
    return list(zip(pts, pts[1:]))
water_hash = collections.defaultdict(list)
for wi, (kind, width, pts, name) in enumerate(river_lines):
    for a, b in segs_of(pts):
        for gx in range(int(min(a[0], b[0]) // WGRID), int(max(a[0], b[0]) // WGRID) + 1):
            for gy in range(int(min(a[1], b[1]) // WGRID), int(max(a[1], b[1]) // WGRID) + 1):
                water_hash[(gx, gy)].append((wi, a, b))

def near_water(p, reach):
    out = []
    for gx in range(int((p[0] - reach) // WGRID), int((p[0] + reach) // WGRID) + 1):
        for gy in range(int((p[1] - reach) // WGRID), int((p[1] + reach) // WGRID) + 1):
            out += water_hash.get((gx, gy), [])
    return out

def inter(p1, p2, q1, q2):
    r = (p2[0] - p1[0], p2[1] - p1[1]); sv = (q2[0] - q1[0], q2[1] - q1[1])
    den = r[0] * sv[1] - r[1] * sv[0]
    if abs(den) < 1e-12:
        return None
    t = ((q1[0] - p1[0]) * sv[1] - (q1[1] - p1[1]) * sv[0]) / den
    u = ((q1[0] - p1[0]) * r[1] - (q1[1] - p1[1]) * r[0]) / den
    if 0 <= t <= 1 and 0 <= u <= 1:
        return (p1[0] + r[0] * t, p1[1] + r[1] * t)
    return None

def proj(p, a, b):
    vx, vy = b[0] - a[0], b[1] - a[1]
    L2 = vx * vx + vy * vy or 1e-12
    t = max(0, min(1, ((p[0] - a[0]) * vx + (p[1] - a[1]) * vy) / L2))
    return (a[0] + vx * t, a[1] + vy * t), t

def arclen(pts):
    s = [0.0]
    for a, b in segs_of(pts):
        s.append(s[-1] + math.dist(a, b))
    return s

def at_s(pts, ss, target):
    for i in range(len(pts) - 1):
        if ss[i] <= target <= ss[i + 1]:
            f = (target - ss[i]) / ((ss[i + 1] - ss[i]) or 1)
            return (pts[i][0] + (pts[i + 1][0] - pts[i][0]) * f, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * f)
    return pts[-1] if target > ss[-1] else pts[0]

def s_of(pts, ss, x):
    best = (1e18, 0)
    for i, (a, b) in enumerate(segs_of(pts)):
        q, t = proj(x, a, b)
        dd = math.dist(q, x)
        if dd < best[0]:
            best = (dd, ss[i] + t * (ss[i + 1] - ss[i]))
    return best[1]

def find_crossings(pts):
    found = []
    for a, b in segs_of(pts):
        seen = set()
        for gx in range(int(min(a[0], b[0]) // WGRID), int(max(a[0], b[0]) // WGRID) + 1):
            for gy in range(int(min(a[1], b[1]) // WGRID), int(max(a[1], b[1]) // WGRID) + 1):
                for wi, q1, q2 in water_hash.get((gx, gy), ()):
                    key = (wi, q1, q2)
                    if key in seen:
                        continue
                    seen.add(key)
                    x = inter(a, b, q1, q2)
                    if x and not any(math.dist(x, f[0]) < 10 and f[1] == wi for f in found):
                        found.append((x, wi, (b[0] - a[0], b[1] - a[1]), (q2[0] - q1[0], q2[1] - q1[1])))
    return found

PATCHES = []           # (water index, centre, length): a stretch of stream made water, for a bridge
bridge_names = collections.Counter()
road_bridges = collections.defaultdict(list)    # road index -> [(crossing point, name)]
for ri, o in enumerate(roads):
    if o['class'] == 'path':
        continue
    pts = [tuple(p) for p in o['points']]
    for x, wi, rdir, wdir in find_crossings(pts):
        kind, width, wpts, wname = river_lines[wi]
        if min(x[0], x[1], W - x[0], H - x[1]) < width / 2 + 10:
            # at the map's edge, where no bridge fits: the road's piece is left out
            o['drop'] = True
            break
        if kind == 'river' and o['class'] == 'track':
            AUTO_FORDS.append({'water': wname, 'at': x, 'length': 26})
            continue
        if kind == 'stream':
            PATCHES.append((wi, x, WIDTH[o['class']] + 12))
        # a bridge: the road crosses square to the grid
        ss = arclen(pts)
        sx = s_of(pts, ss, x)
        D = width / 2 + 7
        horiz = abs(wdir[1]) >= abs(wdir[0])      # square across the water, not along the road
        sign = 1 if (rdir[0] if horiz else rdir[1]) >= 0 else -1
        ax = (sign, 0) if horiz else (0, sign)
        before = [p for p, s_ in zip(pts, ss) if s_ < sx - D - 2.5]
        after = [p for p, s_ in zip(pts, ss) if s_ > sx + D + 2.5]
        p1 = (x[0] - ax[0] * D, x[1] - ax[1] * D)
        p2 = (x[0] + ax[0] * D, x[1] + ax[1] * D)
        pts = before + [p1, p2] + after
        place = min(hand['buildingPlaces'], key=lambda n: math.dist(centres_early[n], x))
        place = hand.get('placeShort', {}).get(place, place)
        bridge_names[place] += 1
        nm = f"{place} bridge" + (f" {bridge_names[place]}" if bridge_names[place] > 1 else "")
        road_bridges[ri].append((x, nm))
    o['points'] = pts

# keep roads off the water they run beside
for ri, o in enumerate(roads):
    if o['class'] == 'path':
        continue
    half = WIDTH[o['class']] / 2
    keep_clear = [x for x, _ in road_bridges.get(ri, [])]
    pts = [tuple(p) for p in o['points']]
    dense_pts = [pts[0]]
    for a, b in segs_of(pts):
        n = max(1, int(math.dist(a, b) / 3)) if near_water(a, 30) or near_water(b, 30) else 1
        dense_pts += [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(1, n + 1)]
    moved = []
    for p in dense_pts:
        if any(math.dist(p, x) < 16 for x in keep_clear):
            moved.append(p)
            continue
        q = p
        for _ in range(3):
            best = None
            for wi, a, b in near_water(q, 20):
                kind, width, _, _ = river_lines[wi]
                c, _t = proj(q, a, b)
                need = width / 2 + half + 1.5
                dd = math.dist(c, q)
                if dd < need and (best is None or need - dd > best[0]):
                    if dd > 1e-6:
                        n_ = ((q[0] - c[0]) / dd, (q[1] - c[1]) / dd)
                    else:
                        L = math.dist(a, b) or 1
                        n_ = (-(b[1] - a[1]) / L, (b[0] - a[0]) / L)
                    best = (need - dd, n_)
            if not best:
                break
            q = (q[0] + best[1][0] * (best[0] + 0.1), q[1] + best[1][1] * (best[0] + 0.1))
        moved.append((min(max(q[0], 0), W), min(max(q[1], 0), H)))
    moved = spaced(dp(moved, 0.4), 2.2)
    o['points'] = [rnd(p) for p in moved]
    if ri in road_bridges:
        still = [xn for xn in road_bridges[ri] if any(math.dist(xn[0], c[0]) < 12 for c in find_crossings(moved))]
        if still:
            ren = hand.get('bridgeRename', {})
            o['bridges'] = [ren.get(nm, {'name': nm}) for x, nm in sorted(still, key=lambda xn: s_of(moved, arclen(moved), xn[0]))]
roads = [o for o in roads if len(o['points']) >= 2 and not o.get('drop')]

# ---------- emit the water ----------
lines = []
for kind, width, pts, name in river_lines:
    for k, seg in split_at_fords(kind, width, pts, name):
        add_line(k, [rnd(p) for p in seg], width, name)
for wi, x, length in PATCHES:
    kind, width, pts, name = river_lines[wi]
    ss = arclen(pts)
    sx = s_of(pts, ss, x)
    seg = [at_s(pts, ss, sx - length / 2 + i * 2) for i in range(int(length / 2) + 1)]
    seg = spaced(seg, 2.2)
    if len(seg) >= 2:
        add_line('river', [rnd(p) for p in seg], max(6, width), name)
lines.sort(key=lambda l: l['kind'] != 'stream')
for e in d['elements']:
    t = e.get('tags', {})
    if e['type'] == 'way' and (t.get('barrier') == 'hedge' or t.get('natural') == 'tree_row') and 'geometry' in e:
        pts = [game(p['lat'], p['lon']) for p in e['geometry']]
        for piece in clip_line(pts):
            piece = spaced(dp(piece, 1.0), 3.0)
            if len(piece) >= 2 and sum(math.dist(a, b) for a, b in zip(piece, piece[1:])) >= 20:
                add_line('hedgerow', [rnd(p) for p in piece], 2)
for i, l in enumerate(lines):
    l['id'] = f'l{i + 1}'
print(f"{len(AUTO_FORDS)} fords, {len(PATCHES)} stream bridges, {sum(len(v) for v in road_bridges.values())} bridges", file=sys.stderr)

# ---------- buildings ----------
GRID = 10.0
road_hash = collections.defaultdict(list)
for o in roads:
    if o['class'] == 'path':
        continue
    half = WIDTH[o['class']] / 2
    pts = o['points']
    for a, b in zip(pts, pts[1:]):
        n = max(1, int(math.dist(a, b)))
        for i in range(n + 1):
            p = (a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n)
            road_hash[(int(p[0] // GRID), int(p[1] // GRID))].append((p, half))
for l in lines:
    if l['kind'] == 'hedgerow':
        continue
    half = l['width'] / 2 + 2
    pts = l['points']
    for a, b in zip(pts, pts[1:]):
        n = max(1, int(math.dist(a, b)))
        for i in range(n + 1):
            p = (a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n)
            road_hash[(int(p[0] // GRID), int(p[1] // GRID))].append((p, half))

def rect_dist(r, p):
    x, y, w, h = r
    return math.hypot(max(x - p[0], 0, p[0] - x - w), max(y - p[1], 0, p[1] - y - h))

def blocked(r):
    x, y, w, h = r
    for gx in range(int((x - 8) // GRID), int((x + w + 8) // GRID) + 1):
        for gy in range(int((y - 8) // GRID), int((y + h + 8) // GRID) + 1):
            for p, half in road_hash.get((gx, gy), ()):
                if rect_dist(r, p) < half + 0.6:
                    return True
    return False

def oriented(poly):
    """Length, width and angle of the smallest rectangle around a polygon (over its edges' directions)."""
    best = None
    for a, b in zip(poly, poly[1:] + poly[:1]):
        ang = math.atan2(b[1] - a[1], b[0] - a[0])
        c, s = math.cos(ang), math.sin(ang)
        us = [p[0] * c + p[1] * s for p in poly]
        vs = [-p[0] * s + p[1] * c for p in poly]
        A = (max(us) - min(us)) * (max(vs) - min(vs))
        if best is None or A < best[0]:
            best = (A, max(us) - min(us), max(vs) - min(vs), ang)
    return best[1], best[2], best[3]

centres = {n: place_game(n) for n in PLACES}
SHORT = hand.get('placeShort', {})
cand = []
for e in d['elements']:
    t = e.get('tags', {})
    if e['type'] != 'way' or 'building' not in t or 'geometry' not in e:
        continue
    g = [(p['lat'], p['lon']) for p in e['geometry']]
    rp = [real(*p) for p in g[:-1]]
    if len(rp) < 3 or area(rp) < hand['minBuildingArea']:
        continue
    gp = [game(*p) for p in g[:-1]]
    cx = sum(p[0] for p in gp) / len(gp)
    cy = sum(p[1] for p in gp) / len(gp)
    if not (6 <= cx <= W - 6 and 6 <= cy <= H - 6):
        continue
    L, Wd, ang = oriented(gp)
    if abs(math.cos(ang)) >= abs(math.sin(ang)):
        w, h = L, Wd
    else:
        w, h = Wd, L
    # a diagonal house gets a squarer footprint of the same area
    diag = abs(math.sin(2 * ang))
    if diag > 0.5:
        s = math.sqrt(w * h)
        w = h = s
    w = max(4, 2 * round(w / 2))
    h = max(4, 2 * round(h / 2))
    x = 2 * round((cx - w / 2) / 2)
    y = 2 * round((cy - h / 2) / 2)
    cand.append((w * h, (x, y, w, h), (cx, cy), t.get('name')))

cand.sort(key=lambda c: -c[0])
occupied = set()
reserved = [tuple(p['at']) for p in hand['points']]
buildings = []
names = collections.Counter()
def cells(r):
    x, y, w, h = r
    return {(i, j) for i in range(int(x // 2), int((x + w) // 2)) for j in range(int(y // 2), int((y + h) // 2))}

def try_place(r):
    if r[2] < 4 or r[3] < 4:
        return False
    c = cells(r)
    if c & occupied or blocked(r):
        return False
    if any(rect_dist(r, p) < 8 for p in reserved):
        return False
    return True

for _, r, c, bname in cand:
    placed = None
    if try_place(r):
        placed = r
    else:
        x, y, w, h = r
        for cut in (2, 4):
            for cand_r in [(x + cut, y, w - cut, h), (x, y, w - cut, h), (x, y + cut, w, h - cut), (x, y, w, h - cut),
                           (x + cut, y + cut, w - 2 * cut, h - 2 * cut) if cut == 2 else (x, y, 0, 0)]:
                if try_place(cand_r):
                    placed = cand_r
                    break
            if placed:
                break
    if not placed:
        continue
    near = min(hand['buildingPlaces'], key=lambda n: math.dist(centres[n], c))
    names[near] += 1
    occupied |= cells(placed)
    buildings.append({'id': '', 'name': f'{SHORT.get(near, near)} {names[near]}', 'rect': list(placed), 'pos': c})

# named landmarks: the biggest building nearest each landmark gets its name
for lm in hand.get('landmarks', []):
    b = min(buildings, key=lambda b: math.dist(b['pos'], lm['at']))
    b['name'] = lm['name']
buildings.sort(key=lambda b: (b['pos'][1], b['pos'][0]))
for i, b in enumerate(buildings):
    b['id'] = f'b{i + 1}'
    del b['pos']

# ---------- labels ----------
labels = []
for lab in hand['labels']:
    if lab.get('place'):
        at = place_game(lab['place'])
        at = [round(at[0] + lab.get('dx', 0)), round(at[1] + lab.get('dy', 0))]
    else:
        at = lab['at']
    labels.append({'id': f't{len(labels) + 1}', 'kind': lab['kind'], 'text': lab['text'], 'at': at})

for o in roads:
    del o['osm']

# ---------- hills ----------
hills = [{'height': h['height'], 'points': h['points'], 'smooth': True} for h in hand.get('hills', [])]
valley = hand.get('valley')
if valley:
    # the slopes: everything a tier's distance or more from the valley floor, in tiers that stack;
    # drawn well past the map's edge so the ground keeps rising off it
    floor = Polygon(valley['floor'])
    far = box(-valley['beyond'], -valley['beyond'], W + valley['beyond'], H + valley['beyond'])
    for tier in valley['tiers']:
        # [from, height]: everything past `from` m off the floor; [from, to, height]: a band, a shoulder of the slope
        dist, height = tier[0], tier[-1]
        g = far.difference(floor.buffer(dist, quad_segs=8))
        if len(tier) == 3:
            g = g.intersection(floor.buffer(tier[1], quad_segs=8))
        parts = list(g.geoms) if hasattr(g, 'geoms') else [g]
        for q in sorted(parts, key=lambda q: (q.centroid.y, q.centroid.x)):
            if q.area < 2000 or not q.intersects(MAP):
                continue
            # where a tier's edge meets the map's at a slant, the wedge inside is too thin for a hill:
            # inside the map keep only what a 21 m disc covers; outside it, everything
            inside = q.intersection(MAP).buffer(-10.5, join_style=2).buffer(10.5, quad_segs=4)
            q = unary_union([inside, q.difference(MAP)]).buffer(0.5, join_style=2).buffer(-0.5, join_style=2)
            if hasattr(q, 'geoms'):
                q = max(q.geoms, key=lambda x: x.area)
            pts = list(q.exterior.simplify(valley.get('simplify', 4)).coords)[:-1]
            pts = spaced(pts, 4.0, closed=True)
            # dense already: drawn as it is, so the trim at the map's edge holds
            hills.append({'height': height, 'points': [rnd(p) for p in pts], 'smooth': False})

doc = {
    'format': 1, 'name': hand['name'], 'cellSize': 2, 'size': {'width': W, 'height': H}, 'elevation': hand['elevation'],
    'areas': areas,
    'hills': [{'id': f'h{i + 1}', 'height': h['height'], 'points': h['points'], 'smooth': h['smooth']} for i, h in enumerate(hills)],
    'lines': lines, 'roads': roads, 'buildings': buildings, 'bridges': hand.get('handBridges', []),
    'sectors': hand['sectors'], 'points': hand['points'], 'approaches': [], 'labels': labels,
}
json.dump(doc, open(OUT, 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
print(f"{len(areas)} areas, {len(lines)} lines, {len(roads)} roads, {len(buildings)} buildings", file=sys.stderr)
# where the places land, for writing hand.json
for n in hand['buildingPlaces']:
    x, y = centres[n]
    print(f"  {n}: ({x:.0f}, {y:.0f})", file=sys.stderr)
