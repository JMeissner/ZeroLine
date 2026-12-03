// What a feature covers on the map, as the tools see it: its drawn outline, whether a point
// hits it, and the nearest of its points.
import type { Flatten } from '../../bridge/mapSource';
import { type Doc, type Feature, type FeatureKey, isPathList, isRing, LISTS, type ListName, type Point } from '../doc/doc';
import { snapVertex } from '../doc/edits';
import { closestOnLine, distance, insideRing } from './geometry';
import { type EditorContext, reach, type StyleInfo } from './Tool';

/** A road's width in meters: its own, else its class's fixed width, else its lanes'. */
export function roadWidth(road: { class: string; lanes?: number; width?: number }, style: StyleInfo): number {
  const c = style.roadClasses[road.class];
  return road.width ?? c?.width ?? (road.lanes ?? c?.lanes ?? 1) * style.laneWidth + 2 * style.shoulder;
}

/** The feature's line (for path features, as drawn), its rectangle's corners, or its point. */
export function outline(list: ListName, feature: Feature, flatten: Flatten): Point[] {
  if ('points' in feature) {
    if (!isPathList(list)) return feature.points;
    return flatten(feature.points, feature.smooth ?? false, isRing(list), feature.corners ?? []);
  }
  if ('rect' in feature) {
    const [x, y, w, h] = feature.rect;
    return [
      [x, y],
      [x + w, y],
      [x + w, y + h],
      [x, y + h],
    ];
  }
  return [feature.at];
}

/** Half the width of what's drawn along a line feature (0 for an outline). */
function halfWidth(list: ListName, feature: Feature, style: StyleInfo): number {
  if (list === 'roads' && 'class' in feature) return roadWidth(feature, style) / 2;
  if (list === 'lines' && 'width' in feature) return feature.width / 2;
  return 0;
}

/** Whether `p` hits the feature: inside a ring or rectangle, near a line or a point. */
export function hits(list: ListName, feature: Feature, p: Point, context: EditorContext): boolean {
  const line = outline(list, feature, context.flatten);
  const near = reach(context);
  if ('at' in feature) return distance(p, feature.at) <= near * 1.5;
  if ('rect' in feature || (isPathList(list) && isRing(list))) return insideRing(p, line);
  const closest = closestOnLine(p, line, false);
  return closest !== undefined && closest.distance <= halfWidth(list, feature, context.style) + near;
}

/** The order features are picked in when several lie under the pointer: small and on top first. */
const PICK_ORDER: readonly ListName[] = ['points', 'labels', 'bridges', 'buildings', 'approaches', 'roads', 'lines', 'hills', 'areas', 'sectors'];

/** The feature under `p` that a click picks, if any: visible and unlocked only, the
 * topmost of a list (painted last) first. `only` restricts it to some lists. */
export function pick(doc: Doc, p: Point, context: EditorContext, only: readonly ListName[] = LISTS): FeatureKey | undefined {
  for (const list of PICK_ORDER) {
    if (!only.includes(list) || context.hidden.includes(list) || context.locked.includes(list)) continue;
    const items = doc[list] as Feature[];
    for (let i = items.length - 1; i >= 0; i--) {
      const f = items[i];
      if (f && hits(list, f, p, context)) return { list, id: f.id };
    }
  }
  return undefined;
}

/** Every vertex the pointer may snap to: path points, rectangle corners and map points of
 * visible features. */
export function snapTargets(doc: Doc, context: Pick<EditorContext, 'hidden'>, skip?: FeatureKey): Point[] {
  const out: Point[] = [];
  for (const list of LISTS) {
    if (context.hidden.includes(list)) continue;
    for (const f of doc[list] as Feature[]) {
      if (skip && skip.list === list && skip.id === f.id) continue;
      if ('points' in f) out.push(...f.points);
      else if ('rect' in f) {
        const [x, y, w, h] = f.rect;
        out.push([x, y], [x + w, y], [x + w, y + h], [x, y + h]);
      } else out.push(f.at);
    }
  }
  return out;
}

/** The index of the feature's point nearest `p`, if within reach. */
export function nearestPoint(points: readonly Point[], p: Point, within: number): number | undefined {
  let best: number | undefined;
  let bestDistance = within;
  points.forEach((q, i) => {
    const d = distance(p, q);
    if (d <= bestDistance) {
      best = i;
      bestDistance = d;
    }
  });
  return best;
}

/** Where a click at `p` puts a point: on a nearby vertex of another feature if there is
 * one (`target`), else on the 0.5 m grid. */
export function snapped(p: Point, context: EditorContext, skip?: FeatureKey): { at: Point; target: boolean } {
  const targets = snapTargets(context.doc, context, skip);
  const i = nearestPoint(targets, p, reach(context));
  const t = i === undefined ? undefined : targets[i];
  return t ? { at: t, target: true } : { at: snapVertex(p), target: false };
}

/** `[x0, y0, x1, y1]` (m). */
export type Box = [number, number, number, number];

/** The box two corners make, either way round. */
export function boxOf(a: Point, b: Point): Box {
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
}

const inBox = (p: Point, [x0, y0, x1, y1]: Box) => p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1;

/** Whether the segment `a`–`b` crosses the box's edge or lies in it. */
function segmentTouches(a: Point, b: Point, box: Box): boolean {
  if (inBox(a, box) || inBox(b, box)) return true;
  const [x0, y0, x1, y1] = box;
  const edges: [Point, Point][] = [
    [[x0, y0], [x1, y0]],
    [[x1, y0], [x1, y1]],
    [[x1, y1], [x0, y1]],
    [[x0, y1], [x0, y0]],
  ];
  const side = (p: Point, q: Point, r: Point) => Math.sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
  return edges.some(([c, d]) => side(a, b, c) !== side(a, b, d) && side(c, d, a) !== side(c, d, b));
}

/** The visible, unlocked features wholly inside `box`, or (`touch`) touching it. Sectors are
 * only picked when wholly inside, so a box over a village doesn't take the sector too. */
export function featuresIn(doc: Doc, box: Box, touch: boolean, context: EditorContext): FeatureKey[] {
  const out: FeatureKey[] = [];
  for (const list of LISTS) {
    if (context.hidden.includes(list) || context.locked.includes(list)) continue;
    for (const f of doc[list] as Feature[]) {
      const line = outline(list, f, context.flatten);
      const closed = 'rect' in f || (isPathList(list) && isRing(list));
      const inside = line.every((p) => inBox(p, box));
      const touches =
        touch && list !== 'sectors' && (line.some((p, i) => segmentTouches(p, line[(i + 1) % line.length] ?? p, box) && (closed || i < line.length - 1)) || insideRing([box[0], box[1]], closed ? line : []));
      if (inside || touches) out.push({ list, id: f.id });
    }
  }
  return out;
}

/** The box around the features' outlines. */
export function boxAround(doc: Doc, keys: readonly FeatureKey[], flatten: EditorContext['flatten']): Box | undefined {
  const points = keys.flatMap((k) => {
    const f = (doc[k.list] as Feature[]).find((x) => x.id === k.id);
    return f ? outline(k.list, f, flatten) : [];
  });
  if (points.length === 0) return undefined;
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}
