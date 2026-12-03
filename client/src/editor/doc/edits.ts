// Pure edits of a document: each takes a `Doc` and returns a new one (or the same object
// when nothing changed). Tools and the inspector build on these.
import {
  type Doc,
  type Feature,
  type FeatureKey,
  type Features,
  ID_PREFIX,
  isPathList,
  isRing,
  type ListName,
  type PathFeature,
  type Point,
  sameKey,
} from './doc';

/** Vertices are kept on a 0.5 m grid (the format's precision). */
export const VERTEX_STEP = 0.5;

export function snapVertex(p: Point): Point {
  const r = (v: number) => Math.round(v / VERTEX_STEP) * VERTEX_STEP + 0;
  return [r(p[0]), r(p[1])];
}

export function findFeature<K extends ListName>(doc: Doc, list: K, id: string): Features[K] | undefined {
  return (doc[list] as Features[K][]).find((f) => f.id === id);
}

export function featureAt(doc: Doc, key: FeatureKey): Feature | undefined {
  return findFeature(doc, key.list, key.id);
}

function withList<K extends ListName>(doc: Doc, list: K, items: Features[K][]): Doc {
  return { ...doc, [list]: items };
}

export function replaceFeature<K extends ListName>(doc: Doc, list: K, feature: Features[K]): Doc {
  const items = doc[list] as Features[K][];
  const i = items.findIndex((f) => f.id === feature.id);
  if (i < 0 || items[i] === feature) return doc;
  return withList(doc, list, items.map((f, j) => (j === i ? feature : f)));
}

export function addFeature<K extends ListName>(doc: Doc, list: K, feature: Features[K]): Doc {
  return withList(doc, list, [...(doc[list] as Features[K][]), feature]);
}

export function removeFeatures(doc: Doc, keys: readonly FeatureKey[]): Doc {
  if (keys.length === 0) return doc;
  let next = doc;
  for (const list of new Set(keys.map((k) => k.list))) {
    const items = next[list] as Feature[];
    next = withList(next, list, items.filter((f) => !keys.some((k) => sameKey(k, { list, id: f.id }))) as Features[typeof list][]);
  }
  return next;
}

/** The first free id in a list: `r1`, `r2`, …, counting past every id in the file. */
export function nextId(doc: Doc, list: ListName): string {
  const prefix = ID_PREFIX[list];
  const taken = new Set<string>();
  for (const l of Object.keys(ID_PREFIX) as ListName[]) for (const f of doc[l] as Feature[]) taken.add(f.id);
  let n = (doc[list] as Feature[]).length + 1;
  while (taken.has(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
}

/** `base 1`, `base 2`, …: the first name no feature of the list has. */
export function uniqueName(doc: Doc, list: ListName, base: string): string {
  const names = new Set((doc[list] as Feature[]).map((f) => ('name' in f ? f.name : undefined)));
  let n = 1;
  while (names.has(`${base} ${n}`)) n++;
  return `${base} ${n}`;
}

const shift = (p: Point, d: Point): Point => snapVertex([p[0] + d[0], p[1] + d[1]]);

/** A feature moved by `d` meters. */
export function moved<F extends Feature>(feature: F, d: Point): F {
  if ('points' in feature) return { ...feature, points: feature.points.map((p) => shift(p, d)) };
  if ('rect' in feature) {
    const [x, y] = shift([feature.rect[0], feature.rect[1]], d);
    return { ...feature, rect: [x, y, feature.rect[2], feature.rect[3]] };
  }
  return { ...feature, at: shift(feature.at, d) };
}

export function moveFeatures(doc: Doc, keys: readonly FeatureKey[], d: Point): Doc {
  let next = doc;
  for (const key of keys) {
    const f = featureAt(next, key);
    if (f) next = replaceFeature(next, key.list, moved(f, d));
  }
  return next;
}

/** Copies of the features, moved by `offset`, with new ids and names. */
export function duplicateFeatures(doc: Doc, keys: readonly FeatureKey[], offset: Point): { doc: Doc; keys: FeatureKey[] } {
  let next = doc;
  const copies: FeatureKey[] = [];
  for (const key of keys) {
    const f = featureAt(doc, key);
    if (!f) continue;
    const id = nextId(next, key.list);
    const copy = { ...moved(f, offset), id };
    if ('name' in copy && copy.name) copy.name = uniqueName(next, key.list, copy.name.replace(/ \d+$/, ''));
    next = addFeature(next, key.list, copy as Features[typeof key.list]);
    copies.push({ list: key.list, id });
  }
  return { doc: next, keys: copies };
}

/** Moves a feature `by` places in its list: later areas paint over earlier ones. */
export function reorder(doc: Doc, key: FeatureKey, by: number): Doc {
  const items = [...(doc[key.list] as Feature[])];
  const i = items.findIndex((f) => f.id === key.id);
  const j = Math.max(0, Math.min(items.length - 1, i + by));
  if (i < 0 || i === j) return doc;
  const [f] = items.splice(i, 1);
  if (f) items.splice(j, 0, f);
  return withList(doc, key.list, items as Features[typeof key.list][]);
}

function pathFeature(doc: Doc, key: FeatureKey): PathFeature | undefined {
  if (!isPathList(key.list)) return undefined;
  return findFeature(doc, key.list, key.id);
}

/** The fewest points a feature of the list can have. */
export function minPoints(list: ListName): number {
  return isPathList(list) && isRing(list) ? 3 : 2;
}

export function setVertex(doc: Doc, key: FeatureKey, index: number, p: Point): Doc {
  const f = pathFeature(doc, key);
  if (!f || index < 0 || index >= f.points.length) return doc;
  const points = f.points.map((q, i) => (i === index ? snapVertex(p) : q));
  return replaceFeature(doc, key.list, { ...f, points } as Features[typeof key.list]);
}

/** Corner indices after inserting (`by` 1) or removing (`by` −1) the point at `index`. */
function shiftCorners(corners: readonly number[] | undefined, index: number, by: 1 | -1): number[] {
  return (corners ?? []).filter((c) => by === 1 || c !== index).map((c) => (c >= index ? c + by : c));
}

function withCorners<F extends PathFeature>(f: F, corners: number[]): F {
  const next = { ...f, corners };
  if (corners.length === 0) delete (next as { corners?: number[] }).corners;
  return next;
}

/** A new point before `index` (at the end when `index` is the length). */
export function insertVertex(doc: Doc, key: FeatureKey, index: number, p: Point): Doc {
  const f = pathFeature(doc, key);
  if (!f || index < 0 || index > f.points.length) return doc;
  const points = [...f.points.slice(0, index), snapVertex(p), ...f.points.slice(index)];
  return replaceFeature(doc, key.list, withCorners({ ...f, points }, shiftCorners(f.corners, index, 1)) as Features[typeof key.list]);
}

/** Removes a point, unless the feature would have too few. */
export function removeVertex(doc: Doc, key: FeatureKey, index: number): Doc {
  const f = pathFeature(doc, key);
  if (!f || f.points.length <= minPoints(key.list) || index < 0 || index >= f.points.length) return doc;
  const points = f.points.filter((_, i) => i !== index);
  return replaceFeature(doc, key.list, withCorners({ ...f, points }, shiftCorners(f.corners, index, -1)) as Features[typeof key.list]);
}

/** Makes a point sharp, or smooth again. */
export function toggleCorner(doc: Doc, key: FeatureKey, index: number): Doc {
  const f = pathFeature(doc, key);
  if (!f) return doc;
  const corners = f.corners ?? [];
  const next = corners.includes(index) ? corners.filter((c) => c !== index) : [...corners, index].sort((a, b) => a - b);
  return replaceFeature(doc, key.list, withCorners(f, next) as Features[typeof key.list]);
}

/** A point scaled by `(sx, sy)` about `pivot`. */
const scalePoint = (p: Point, pivot: Point, sx: number, sy: number): Point => [pivot[0] + (p[0] - pivot[0]) * sx, pivot[1] + (p[1] - pivot[1]) * sy];

/** A point turned by `angle` radians about `pivot`. */
const turnPoint = (p: Point, pivot: Point, angle: number): Point => {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const [dx, dy] = [p[0] - pivot[0], p[1] - pivot[1]];
  return [pivot[0] + dx * c - dy * s, pivot[1] + dx * s + dy * c];
};

/** A rectangle on the cell grid around two corners, at least a cell a side. */
function gridRect(a: Point, b: Point, cell: number): [number, number, number, number] {
  const snap = (v: number) => Math.round(v / cell) * cell;
  const [x0, x1] = [snap(Math.min(a[0], b[0])), snap(Math.max(a[0], b[0]))];
  const [y0, y1] = [snap(Math.min(a[1], b[1])), snap(Math.max(a[1], b[1]))];
  return [x0, y0, Math.max(cell, x1 - x0), Math.max(cell, y1 - y0)];
}

/** Applies `point` to every point of the features; a building or bridge stays square to the
 * grid: `rect` decides where it goes. */
function transformFeatures(doc: Doc, keys: readonly FeatureKey[], point: (p: Point) => Point, rect: (r: [number, number, number, number]) => [number, number, number, number], angle = 0): Doc {
  let next = doc;
  for (const key of keys) {
    const f = featureAt(next, key);
    if (!f) continue;
    let changed: Feature;
    if ('points' in f) changed = { ...f, points: f.points.map((p) => snapVertex(point(p))) };
    else if ('rect' in f) changed = { ...f, rect: rect(f.rect as [number, number, number, number]) };
    else if ('text' in f) changed = { ...f, at: snapVertex(point(f.at)), ...(angle !== 0 ? { angle: Math.round(((f.angle ?? 0) + (angle * 180) / Math.PI) * 10) / 10 } : {}) };
    else changed = { ...f, at: snapVertex(point(f.at)) };
    next = replaceFeature(next, key.list, changed as Features[typeof key.list]);
  }
  return next;
}

/** The features scaled by `(sx, sy)` about `pivot`; buildings and bridges move and resize on
 * the grid. */
export function scaleFeatures(doc: Doc, keys: readonly FeatureKey[], pivot: Point, sx: number, sy: number): Doc {
  return transformFeatures(
    doc,
    keys,
    (p) => scalePoint(p, pivot, sx, sy),
    ([x, y, w, h]) => gridRect(scalePoint([x, y], pivot, sx, sy), scalePoint([x + w, y + h], pivot, sx, sy), doc.cellSize),
  );
}

/** The features turned by `angle` radians about `pivot`; buildings and bridges stay square
 * to the grid and only their middle moves. */
export function rotateFeatures(doc: Doc, keys: readonly FeatureKey[], pivot: Point, angle: number): Doc {
  return transformFeatures(
    doc,
    keys,
    (p) => turnPoint(p, pivot, angle),
    ([x, y, w, h]) => {
      const [cx, cy] = turnPoint([x + w / 2, y + h / 2], pivot, angle);
      return gridRect([cx - w / 2, cy - h / 2], [cx + w / 2, cy + h / 2], doc.cellSize);
    },
    angle,
  );
}
