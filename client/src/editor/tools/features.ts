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
