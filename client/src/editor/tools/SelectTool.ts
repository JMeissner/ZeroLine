// Select, move and reshape. A click picks the feature under it (Shift adds or removes it);
// dragging moves the selection. On one selected feature: drag a point to move it, click a
// segment's middle to add one there, Alt-click a point to make it sharp or smooth again,
// drag a road's edge to widen it (by whole lanes), drag a rectangle's corner to resize it.
// Delete removes the picked point or the selection, Ctrl+D duplicates, Esc clears.
import { type Doc, type FeatureKey, isPathList, type Point, sameKey } from '../doc/doc';
import {
  duplicateFeatures,
  featureAt,
  insertVertex,
  moveFeatures,
  removeFeatures,
  removeVertex,
  replaceFeature,
  setVertex,
  snapVertex,
  toggleCorner,
} from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { nearestPoint, outline, pick, roadWidth, snapped } from './features';
import { closestOnLine, distance } from './geometry';
import { DRAG_PX, type EditorContext, type EditorTool, type Effect, edit, type Modifiers, reach, type Sketch } from './Tool';

/** How far a duplicate lands from its original (m). */
const DUPLICATE_OFFSET: Point = [10, 10];
const MAX_LANES = 4;

type Drag =
  | { kind: 'vertex'; key: FeatureKey; index: number }
  | { kind: 'features'; keys: FeatureKey[]; base: Doc }
  | { kind: 'widen'; key: FeatureKey }
  | { kind: 'corner'; key: FeatureKey; corner: number };

type Gesture =
  | { kind: 'idle' }
  | { kind: 'pressed'; from: Point; drag: Drag; group: string }
  | { kind: 'dragging'; from: Point; drag: Drag; group: string; snap: Point | undefined };

let gestures = 0;

export class SelectTool implements EditorTool {
  readonly choice: ToolChoice = { kind: 'select' };
  private gesture: Gesture = { kind: 'idle' };

  down(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    const group = `select-${++gestures}`;
    const press = (drag: Drag) => (this.gesture = { kind: 'pressed', from: at, drag, group });
    const [only] = context.selection;
    const single = context.selection.length === 1 && only ? only : undefined;
    const feature = single && featureAt(context.doc, single);
    if (single && feature && !context.locked.includes(single.list)) {
      // A point of the selected path.
      if ('points' in feature && isPathList(single.list)) {
        const index = nearestPoint(feature.points, at, reach(context));
        if (index !== undefined) {
          if (modifiers.alt) return [edit(toggleCorner(context.doc, single, index), 'Corner')];
          press({ kind: 'vertex', key: single, index });
          return [{ kind: 'vertex', vertex: { key: single, index } }];
        }
        const middle = this.segmentMiddle(feature.points, single.list, at, context);
        if (middle !== undefined) {
          const p = feature.points[middle];
          const q = feature.points[(middle + 1) % feature.points.length];
          if (p && q) {
            const doc = insertVertex(context.doc, single, middle + 1, [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]);
            press({ kind: 'vertex', key: single, index: middle + 1 });
            return [edit(doc, 'Add point', group), { kind: 'vertex', vertex: { key: single, index: middle + 1 } }];
          }
        }
      }
      // The edge of the selected road.
      if (single.list === 'roads' && 'class' in feature) {
        const c = closestOnLine(at, outline('roads', feature, context.flatten), false);
        const half = roadWidth(feature, context.style) / 2;
        if (c && Math.abs(c.distance - half) <= reach(context) && c.distance > reach(context)) {
          press({ kind: 'widen', key: single });
          return [];
        }
      }
      // A corner of the selected rectangle.
      if ('rect' in feature) {
        const corner = nearestPoint(outline(single.list, feature, context.flatten), at, reach(context));
        if (corner !== undefined) {
          press({ kind: 'corner', key: single, corner });
          return [];
        }
      }
    }
    const hit = pick(context.doc, at, context);
    if (!hit) {
      this.gesture = { kind: 'idle' };
      return modifiers.shift ? [] : [{ kind: 'select', selection: [] }];
    }
    const selected = context.selection.some((k) => sameKey(k, hit));
    if (modifiers.shift) {
      this.gesture = { kind: 'idle' };
      return [{ kind: 'select', selection: selected ? context.selection.filter((k) => !sameKey(k, hit)) : [...context.selection, hit] }];
    }
    const keys = selected ? [...context.selection] : [hit];
    press({ kind: 'features', keys, base: context.doc });
    return selected ? [] : [{ kind: 'select', selection: keys }];
  }

  move(at: Point, context: EditorContext): Effect[] {
    const g = this.gesture;
    if (g.kind === 'idle') return [];
    if (g.kind === 'pressed') {
      if (distance(at, g.from) * context.zoom < DRAG_PX) return [];
      this.gesture = { ...g, kind: 'dragging', snap: undefined };
    }
    const drag = this.gesture.kind === 'dragging' ? this.gesture.drag : undefined;
    if (!drag || this.gesture.kind !== 'dragging') return [];
    const group = this.gesture.group;
    switch (drag.kind) {
      case 'vertex': {
        const s = snapped(at, context, drag.key);
        this.gesture.snap = s.target ? s.at : undefined;
        return [edit(setVertex(context.doc, drag.key, drag.index, s.at), 'Move point', group)];
      }
      case 'features': {
        const d = snapVertex([at[0] - this.gesture.from[0], at[1] - this.gesture.from[1]]);
        return [edit(moveFeatures(drag.base, drag.keys, d), drag.keys.length === 1 ? 'Move' : `Move ${drag.keys.length}`, group)];
      }
      case 'widen':
        return this.widen(drag.key, at, context, group);
      case 'corner':
        return this.resize(drag.key, drag.corner, at, context, group);
    }
  }

  up(): Effect[] {
    this.gesture = { kind: 'idle' };
    return [];
  }

  key(key: string, context: EditorContext, modifiers: Modifiers): Effect[] {
    if (key === 'Escape') return [{ kind: 'select', selection: [] }];
    if (key === 'Delete' || key === 'Backspace') {
      const v = context.vertex;
      if (v) {
        const doc = removeVertex(context.doc, v.key, v.index);
        return doc === context.doc ? [{ kind: 'status', text: 'It needs the points it has' }] : [edit(doc, 'Remove point'), { kind: 'vertex', vertex: undefined }];
      }
      const keys = context.selection.filter((k) => !context.locked.includes(k.list));
      if (keys.length === 0) return [];
      return [edit(removeFeatures(context.doc, keys), keys.length === 1 ? 'Delete' : `Delete ${keys.length}`), { kind: 'select', selection: [] }];
    }
    if (modifiers.ctrl && key.toLowerCase() === 'd' && context.selection.length > 0) {
      const copy = duplicateFeatures(context.doc, context.selection, DUPLICATE_OFFSET);
      return [edit(copy.doc, 'Duplicate'), { kind: 'select', selection: copy.keys }];
    }
    return [];
  }

  sketches(): Sketch[] {
    const g = this.gesture;
    return g.kind === 'dragging' && g.snap ? [{ kind: 'snap', at: g.snap }] : [];
  }

  /** The segment whose middle is under the pointer. */
  private segmentMiddle(points: readonly Point[], list: FeatureKey['list'], at: Point, context: EditorContext): number | undefined {
    const ring = list === 'areas' || list === 'hills' || list === 'sectors';
    const n = ring ? points.length : points.length - 1;
    for (let i = 0; i < n; i++) {
      const p = points[i];
      const q = points[(i + 1) % points.length];
      if (p && q && distance(at, [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]) <= reach(context)) return i;
    }
    return undefined;
  }

  /** A road as wide as twice the pointer's distance from its middle: whole lanes, or for a
   * class of fixed width, a width of its own. */
  private widen(key: FeatureKey, at: Point, context: EditorContext, group: string): Effect[] {
    const road = featureAt(context.doc, key);
    if (!road || !('class' in road)) return [];
    const c = closestOnLine(at, outline('roads', road, context.flatten), false);
    if (!c) return [];
    const width = 2 * c.distance;
    const { laneWidth, shoulder, roadClasses } = context.style;
    const next = { ...road };
    delete next.width;
    if (roadClasses[road.class]?.width !== undefined) next.width = Math.max(1, Math.round(width * 2) / 2);
    else next.lanes = Math.max(1, Math.min(MAX_LANES, Math.round((width - 2 * shoulder) / laneWidth)));
    return [edit(replaceFeature(context.doc, 'roads', next), 'Width', group)];
  }

  /** The rectangle with one corner on the cell grid under the pointer, the opposite corner kept. */
  private resize(key: FeatureKey, corner: number, at: Point, context: EditorContext, group: string): Effect[] {
    const f = featureAt(context.doc, key);
    if (!f || !('rect' in f) || (key.list !== 'buildings' && key.list !== 'bridges')) return [];
    const cell = context.doc.cellSize;
    const [x, y, w, h] = f.rect;
    const corners: Point[] = [
      [x, y],
      [x + w, y],
      [x + w, y + h],
      [x, y + h],
    ];
    const fixed = corners[(corner + 2) % 4] ?? [x, y];
    const moved: Point = [Math.round(at[0] / cell) * cell, Math.round(at[1] / cell) * cell];
    const x0 = Math.min(fixed[0], moved[0]);
    const y0 = Math.min(fixed[1], moved[1]);
    const rect: [number, number, number, number] = [x0, y0, Math.max(cell, Math.abs(moved[0] - fixed[0])), Math.max(cell, Math.abs(moved[1] - fixed[1]))];
    return [edit(replaceFeature(context.doc, key.list, { ...f, rect }), 'Resize', group)];
  }
}
