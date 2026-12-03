// Select, move and reshape. A click picks the feature under it (Shift adds or removes it);
// dragging moves the selection; dragging on empty ground draws a box that picks what's
// wholly inside it (Alt: what it touches; Shift adds). On one selected feature: drag a point
// to move it, click a segment's middle to add one there, Alt-click a point to make it sharp
// or smooth again, drag a road's edge to widen it (by whole lanes), drag a rectangle's corner
// to resize it. Two or more get a frame: drag a corner to scale them (Shift keeps the aspect,
// Alt scales about the middle), the top handle to turn them (Shift snaps to 15°).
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
  rotateFeatures,
  scaleFeatures,
  setVertex,
  snapVertex,
  toggleCorner,
} from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { type Box, boxAround, boxOf, featuresIn, nearestPoint, outline, pick, roadWidth, snapped } from './features';
import { closestOnLine, distance } from './geometry';
import { DRAG_PX, type EditorContext, type EditorTool, type Effect, edit, type Modifiers, reach, type Sketch } from './Tool';

/** How far a duplicate lands from its original (m). */
const DUPLICATE_OFFSET: Point = [10, 10];
const MAX_LANES = 4;

type Drag =
  | { kind: 'vertex'; key: FeatureKey; index: number }
  | { kind: 'features'; keys: FeatureKey[]; base: Doc }
  | { kind: 'widen'; key: FeatureKey }
  | { kind: 'corner'; key: FeatureKey; corner: number }
  | { kind: 'scale'; keys: FeatureKey[]; base: Doc; box: Box; corner: number }
  | { kind: 'turn'; keys: FeatureKey[]; base: Doc; centre: Point; from: number };

type Gesture =
  | { kind: 'idle' }
  | { kind: 'pressed'; from: Point; drag: Drag; group: string }
  | { kind: 'dragging'; from: Point; drag: Drag; group: string; snap: Point | undefined }
  /** A box being dragged out; a click (no drag) picks `click`, if anything. */
  | { kind: 'marquee'; from: Point; to: Point; touch: boolean; click: FeatureKey | undefined };

/** How far above the frame its turn handle sits, in screen px. */
const TURN_PX = 24;
const SNAP_TURN = Math.PI / 12;

let gestures = 0;

export class SelectTool implements EditorTool {
  readonly choice: ToolChoice = { kind: 'select' };
  readonly hint = 'Click to pick · Shift adds · drag on empty ground to box-select · Alt for what the box touches';
  private gesture: Gesture = { kind: 'idle' };

  down(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    const group = `select-${++gestures}`;
    const press = (drag: Drag) => (this.gesture = { kind: 'pressed', from: at, drag, group });
    const frame = this.frame(context);
    if (frame) {
      const keys = [...context.selection];
      if (distance(frame.turn, at) <= reach(context)) {
        press({ kind: 'turn', keys, base: context.doc, centre: frame.centre, from: Math.atan2(at[1] - frame.centre[1], at[0] - frame.centre[0]) });
        return [];
      }
      const corner = nearestPoint(frame.corners, at, reach(context));
      if (corner !== undefined) {
        press({ kind: 'scale', keys, base: context.doc, box: frame.box, corner });
        return [];
      }
    }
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
    const selected = hit !== undefined && context.selection.some((k) => sameKey(k, hit));
    // Empty ground (sectors cover it all, so a sector not picked yet counts as ground too): a
    // drag draws a box; a click clears the selection, or picks the sector.
    if (!hit || (hit.list === 'sectors' && !selected)) {
      this.gesture = { kind: 'marquee', from: at, to: at, touch: modifiers.alt, click: hit };
      return [];
    }
    if (modifiers.shift) {
      this.gesture = { kind: 'idle' };
      return [{ kind: 'select', selection: selected ? context.selection.filter((k) => !sameKey(k, hit)) : [...context.selection, hit] }];
    }
    const keys = selected ? [...context.selection] : [hit];
    press({ kind: 'features', keys, base: context.doc });
    return selected ? [] : [{ kind: 'select', selection: keys }];
  }

  move(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    const g = this.gesture;
    if (g.kind === 'idle') return [];
    if (g.kind === 'marquee') {
      this.gesture = { ...g, to: at, touch: modifiers.alt };
      return [];
    }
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
      case 'scale':
        return this.scale(drag, at, modifiers, group);
      case 'turn': {
        let angle = Math.atan2(at[1] - drag.centre[1], at[0] - drag.centre[0]) - drag.from;
        if (modifiers.shift) angle = Math.round(angle / SNAP_TURN) * SNAP_TURN;
        const degrees = Math.round((angle * 180) / Math.PI);
        return [edit(rotateFeatures(drag.base, drag.keys, drag.centre, angle), `Turn ${degrees}°`, group)];
      }
    }
  }

  up(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    const g = this.gesture;
    this.gesture = { kind: 'idle' };
    if (g.kind !== 'marquee') return [];
    if (distance(g.from, at) * context.zoom < DRAG_PX) {
      if (g.click) return [{ kind: 'select', selection: modifiers.shift ? [...context.selection, g.click] : [g.click] }];
      return modifiers.shift ? [] : [{ kind: 'select', selection: [] }];
    }
    const boxed = featuresIn(context.doc, boxOf(g.from, at), modifiers.alt, context);
    const selection = modifiers.shift ? [...context.selection, ...boxed.filter((k) => !context.selection.some((s) => sameKey(s, k)))] : boxed;
    return [{ kind: 'select', selection }, { kind: 'status', text: `${selection.length} picked` }];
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

  sketches(context: EditorContext): Sketch[] {
    const g = this.gesture;
    const out: Sketch[] = [];
    if (g.kind === 'dragging' && g.snap) out.push({ kind: 'snap', at: g.snap });
    if (g.kind === 'marquee' && distance(g.from, g.to) * context.zoom >= DRAG_PX) out.push({ kind: 'marquee', from: g.from, to: g.to, touch: g.touch });
    const frame = this.frame(context);
    if (frame && g.kind !== 'marquee') out.push({ kind: 'frame', corners: frame.corners, turn: frame.turn });
    return out;
  }

  /** The frame around two or more picked features that can all be changed. */
  private frame(context: EditorContext): { box: Box; corners: Point[]; centre: Point; turn: Point } | undefined {
    if (context.selection.length < 2 || context.selection.some((k) => context.locked.includes(k.list))) return undefined;
    const box = boxAround(context.doc, context.selection, context.flatten);
    if (!box) return undefined;
    const [x0, y0, x1, y1] = box;
    return {
      box,
      corners: [
        [x0, y0],
        [x1, y0],
        [x1, y1],
        [x0, y1],
      ],
      centre: [(x0 + x1) / 2, (y0 + y1) / 2],
      turn: [(x0 + x1) / 2, y0 - TURN_PX / context.zoom],
    };
  }

  /** The picked features scaled so the dragged corner follows the pointer: about the
   * opposite corner (Alt: the middle), the aspect kept with Shift. */
  private scale(drag: Extract<Drag, { kind: 'scale' }>, at: Point, modifiers: Modifiers, group: string): Effect[] {
    const [x0, y0, x1, y1] = drag.box;
    const corners: Point[] = [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ];
    const corner = corners[drag.corner] ?? [x1, y1];
    const pivot: Point = modifiers.alt ? [(x0 + x1) / 2, (y0 + y1) / 2] : (corners[(drag.corner + 2) % 4] ?? [x0, y0]);
    const ratio = (v: number, from: number, to: number) => (to === from ? 1 : (v - from) / (to - from));
    let sx = ratio(at[0], pivot[0], corner[0]);
    let sy = ratio(at[1], pivot[1], corner[1]);
    if (modifiers.shift) sx = sy = Math.max(Math.abs(sx), Math.abs(sy));
    if (!(Math.abs(sx) > 0.01 && Math.abs(sy) > 0.01)) return [];
    return [edit(scaleFeatures(drag.base, drag.keys, pivot, sx, sy), `Scale ${Math.round(sx * 100)}%`, group)];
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
