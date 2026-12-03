// Draws a building or a bridge: drag a rectangle, snapped to the cell grid. A click places
// a house-sized building there, or, for a bridge, the bridge the compiler would build where
// the road under the click crosses water (map-wasm's proposeBridge), to change by hand.
import type { Bridge, Building } from '../../bridge/mapSource';
import type { Point } from '../doc/doc';
import { addFeature, nextId, uniqueName } from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { distance } from './geometry';
import { DRAG_PX, type EditorContext, type EditorTool, type Effect, edit, type Sketch, TO_SELECT } from './Tool';

export type Rect = [number, number, number, number];

/** A building placed with a click (m). */
const CLICK_BUILDING: [number, number] = [10, 8];

type RectChoice = Extract<ToolChoice, { kind: 'building' | 'bridge' }>;

export class RectTool implements EditorTool {
  private from: Point | undefined;
  private to: Point | undefined;

  constructor(readonly choice: RectChoice) {}

  get hint(): string {
    return this.choice.kind === 'building'
      ? 'Drag a building on the grid · click for a house'
      : 'Drag a bridge on the grid · click a road over water for the one the compiler would build';
  }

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
    if (key !== 'Escape') return [];
    if (!this.from) return [TO_SELECT];
    this.from = this.to = undefined;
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
    const rect = context.proposeBridge(at);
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
