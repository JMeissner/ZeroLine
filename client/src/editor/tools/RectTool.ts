// Draws a building or a bridge: drag a rectangle, snapped to the cell grid. A click places
// a house-sized building there, or, for a bridge, the bridge where the road under the click
// crosses water: over the water along the road, as wide as the road.
import type { Bridge, Building } from '../../bridge/mapSource';
import type { Point } from '../doc/doc';
import { addFeature, nextId, uniqueName } from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { outline, pick, roadWidth } from './features';
import { closestOnLine, distance } from './geometry';
import { DRAG_PX, type EditorContext, type EditorTool, type Effect, edit, type Sketch } from './Tool';

export type Rect = [number, number, number, number];

/** A building placed with a click (m). */
const CLICK_BUILDING: [number, number] = [10, 8];

type RectChoice = Extract<ToolChoice, { kind: 'building' | 'bridge' }>;

export class RectTool implements EditorTool {
  private from: Point | undefined;
  private to: Point | undefined;

  constructor(readonly choice: RectChoice) {}

  down(at: Point): Effect[] {
    this.from = at;
    this.to = at;
    return [];
  }

  move(at: Point): Effect[] {
    if (this.from) this.to = at;
    return [];
  }

  up(at: Point, context: EditorContext): Effect[] {
    const from = this.from;
    this.from = undefined;
    this.to = undefined;
    if (!from) return [];
    const dragged = distance(from, at) * context.zoom >= DRAG_PX;
    if (!dragged) return this.click(at, context);
    const rect = cellRect(from, at, context.doc.cellSize);
    if (Math.min(rect[2], rect[3]) < context.style.minSide) return [{ kind: 'status', text: `At least ${context.style.minSide} m a side` }];
    return this.place(rect, context);
  }

  key(key: string): Effect[] {
    if (key === 'Escape') this.from = undefined;
    return [];
  }

  sketches(context: EditorContext): Sketch[] {
    if (!this.from || !this.to) return [];
    const rect = cellRect(this.from, this.to, context.doc.cellSize);
    return [{ kind: 'rect', rect, hint: Math.min(rect[2], rect[3]) >= context.style.minSide ? 'ok' : 'blocked' }];
  }

  private click(at: Point, context: EditorContext): Effect[] {
    const cell = context.doc.cellSize;
    if (this.choice.kind === 'building') {
      const [w, h] = CLICK_BUILDING;
      const x = Math.round((at[0] - w / 2) / cell) * cell;
      const y = Math.round((at[1] - h / 2) / cell) * cell;
      return this.place([x, y, w, h], context);
    }
    const rect = bridgeOnRoad(at, context);
    return typeof rect === 'string' ? [{ kind: 'status', text: rect }] : this.place(rect, context);
  }

  private place(rect: Rect, context: EditorContext): Effect[] {
    const doc = context.doc;
    if (this.choice.kind === 'building') {
      const id = nextId(doc, 'buildings');
      const building: Building = { id, name: uniqueName(doc, 'buildings', 'House'), rect };
      return [edit(addFeature(doc, 'buildings', building), 'New building'), { kind: 'select', selection: [{ list: 'buildings', id }] }];
    }
    const id = nextId(doc, 'bridges');
    const bridge: Bridge = { id, name: uniqueName(doc, 'bridges', 'Bridge'), rect };
    return [edit(addFeature(doc, 'bridges', bridge), 'New bridge'), { kind: 'select', selection: [{ list: 'bridges', id }] }];
  }
}

/** The cells a drag from `a` to `b` covers, either way round. */
export function cellRect(a: Point, b: Point, cell: number): Rect {
  const x0 = Math.floor(Math.min(a[0], b[0]) / cell) * cell;
  const y0 = Math.floor(Math.min(a[1], b[1]) / cell) * cell;
  const x1 = Math.ceil(Math.max(a[0], b[0]) / cell) * cell;
  const y1 = Math.ceil(Math.max(a[1], b[1]) / cell) * cell;
  return [x0, y0, Math.max(cell, x1 - x0), Math.max(cell, y1 - y0)];
}

/** How far to look along a road for the far bank (m). */
const MAX_SPAN = 200;

/** The bridge for a road crossing water at `at`, or why there's none. The bridge runs
 * along the road's main direction there, over the water cells between the banks, and is as
 * wide as the road (whole cells, at least the minimum). */
export function bridgeOnRoad(at: Point, context: EditorContext): Rect | string {
  const hit = pick(context.doc, at, context, ['roads']);
  const road = hit && context.doc.roads.find((r) => r.id === hit.id);
  if (!road) return 'Click a road where it crosses water';
  const wet = (p: Point) => {
    const t = context.terrainAt(p);
    return t === 'water' || t === 'ford';
  };
  const line = outline('roads', road, context.flatten);
  const c = closestOnLine(at, line, false);
  if (!c || !wet(c.at)) return 'Click a road where it crosses water';
  const a = line[c.segment];
  const b = line[c.segment + 1];
  if (!a || !b) return 'Click a road where it crosses water';
  const across = Math.abs(b[0] - a[0]) >= Math.abs(b[1] - a[1]) ? 0 : 1;
  const cell = context.doc.cellSize;
  // Walk cell by cell along the road's main axis both ways while the cells are water: the
  // bridge spans those cells, and the cells beyond its ends are land.
  const along = c.at[across === 0 ? 0 : 1];
  const centre = (i: number): Point => {
    const m = (i + 0.5) * cell;
    return across === 0 ? [m, c.at[1]] : [c.at[0], m];
  };
  const first = Math.floor(along / cell);
  const reachCells = Math.ceil(MAX_SPAN / cell);
  let low = first;
  while (low - first > -reachCells && wet(centre(low - 1))) low--;
  let high = first;
  while (high - first < reachCells && wet(centre(high + 1))) high++;
  if (wet(centre(low - 1)) || wet(centre(high + 1))) return 'No land on both sides within 200 m';
  const start = low * cell;
  const end = (high + 1) * cell;
  const width = Math.max(context.style.minSide, Math.ceil(roadWidth(road, context.style) / cell) * cell);
  const middle = across === 0 ? c.at[1] : c.at[0];
  const side = Math.round((middle - width / 2) / cell) * cell;
  return across === 0 ? [start, side, end - start, width] : [side, start, width, end - start];
}
