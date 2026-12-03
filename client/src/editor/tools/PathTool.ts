// Draws a feature along points: a road, a line (river, stream, hedgerow), an area, a hill or
// an approach arrow. Click to add a point (Alt-click: a sharp corner), double-click or Enter
// to finish, Backspace to take the last point back, Esc to cancel (again: Select). An outline also closes by
// clicking its first point, and can be dragged freehand (it's simplified to a few smooth
// points). A road started on another road's end continues that road; a click on a road's
// body puts a shared point there (a junction). An approach starts at an entry.
import type { Approach, Area, Hill, Line, Road } from '../../bridge/mapSource';
import { type Doc, type FeatureKey, isRing, type PathList, type Point } from '../doc/doc';
import { addFeature, featureAt, findFeature, insertVertex, nextId, replaceFeature, snapVertex } from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { nearestPoint, outline, pick, roadWidth, snapped } from './features';
import { closestOnLine, distance, simplify } from './geometry';
import { DRAG_PX, type EditorContext, type EditorTool, type Effect, edit, type Modifiers, reach, type Sketch, TO_SELECT } from './Tool';

/** How far a freehand outline may stray from the stroke when it's simplified (m). */
const FREEHAND_TOLERANCE = 2;
/** A new line's width, by kind (m). */
const LINE_WIDTH: Record<string, number> = { river: 14, stream: 4, hedgerow: 2 };
/** A new hill's height (m). */
const HILL_HEIGHT = 10;

type PathChoice = Extract<ToolChoice, { kind: 'road' | 'area' | 'hill' | 'line' | 'approach' }>;

const LIST: Record<PathChoice['kind'], PathList> = { road: 'roads', area: 'areas', hill: 'hills', line: 'lines', approach: 'approaches' };

type Drawing =
  | { kind: 'idle' }
  | {
      kind: 'drawing';
      points: Point[];
      corners: number[];
      /** The road this continues, and whether the new points go before its first. */
      continues: { id: string; atStart: boolean } | undefined;
      /** An approach's entry. */
      entry: string;
      doc: Doc;
    }
  | { kind: 'freehand'; points: Point[] };

export class PathTool implements EditorTool {
  private state: Drawing = { kind: 'idle' };
  private hover: Point | undefined;
  private pressed: Point | undefined;

  constructor(readonly choice: PathChoice) {}

  get hint(): string {
    const closes = this.choice.kind === 'area' || this.choice.kind === 'hill';
    return `Click to add points · Alt for a sharp corner · ${closes ? 'Enter or a click on the first point' : 'Enter or a double click'} to finish · Esc to drop`;
  }

  private get list(): PathList {
    return LIST[this.choice.kind];
  }

  private get ring(): boolean {
    return isRing(this.list);
  }

  down(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    const s = this.state;
    if (s.kind === 'freehand') return [];
    if (s.kind === 'drawing' && modifiers.clicks >= 2) return this.finish();
    const doc = s.kind === 'drawing' ? s.doc : context.doc;
    const point = snapped(at, { ...context, doc });
    if (s.kind === 'idle') return this.begin(at, point.target, context, modifiers);
    // Closing an outline on its first point.
    const first = s.points[0];
    if (this.ring && first && s.points.length >= 3 && distance(at, first) <= reach(context)) return this.finish();
    const junction = this.junction(at, point.target, { ...context, doc: s.doc }, s.continues?.id);
    s.doc = junction.doc;
    s.points.push(junction.at);
    if (modifiers.alt) s.corners.push(s.points.length - 1);
    return [];
  }

  move(at: Point, context: EditorContext): Effect[] {
    this.hover = snapped(at, context).at;
    const s = this.state;
    if (s.kind === 'freehand') {
      const last = s.points.at(-1);
      if (!last || distance(last, at) >= 1) s.points.push(snapVertex(at));
    } else if (s.kind === 'drawing' && this.pressed && this.ring && s.points.length === 1 && distance(at, this.pressed) * context.zoom >= DRAG_PX) {
      this.state = { kind: 'freehand', points: [...s.points, snapVertex(at)] };
    }
    return [];
  }

  up(_at: Point, context: EditorContext): Effect[] {
    this.pressed = undefined;
    const s = this.state;
    if (s.kind !== 'freehand') return [];
    const points = simplify(s.points, FREEHAND_TOLERANCE);
    this.state = { kind: 'drawing', points, corners: [], continues: undefined, entry: '', doc: context.doc };
    return this.finish();
  }

  key(key: string): Effect[] {
    const s = this.state;
    if (key === 'Escape') {
      if (s.kind === 'idle') return [TO_SELECT];
      this.state = { kind: 'idle' };
      return [{ kind: 'status', text: 'Cancelled' }];
    }
    if (s.kind !== 'drawing') return [];
    if (key === 'Enter') return this.finish();
    if (key === 'Backspace') {
      s.points.pop();
      s.corners = s.corners.filter((c) => c < s.points.length);
      if (s.points.length === 0) this.state = { kind: 'idle' };
    }
    return [];
  }

  sketches(context: EditorContext): Sketch[] {
    const s = this.state;
    if (s.kind === 'idle') return this.hover ? [{ kind: 'snap', at: this.hover }] : [];
    const points = s.kind === 'freehand' || !this.hover ? [...s.points] : [...s.points, this.hover];
    const corners = s.kind === 'drawing' ? s.corners : [];
    return [{ kind: 'path', points, closed: this.ring, smooth: true, corners, width: this.width(context) }];
  }

  private begin(at: Point, onVertex: boolean, context: EditorContext, modifiers: Modifiers): Effect[] {
    this.pressed = at;
    const start = { kind: 'drawing' as const, corners: modifiers.alt ? [0] : [], continues: undefined, entry: '', doc: context.doc };
    if (this.choice.kind === 'approach') {
      const entries = context.doc.points.filter((p) => p.kind === 'entry');
      const i = nearestPoint(
        entries.map((e) => e.at),
        at,
        reach(context) * 3,
      );
      const entry = i === undefined ? undefined : entries[i];
      if (!entry) return [{ kind: 'status', text: 'Start an approach at an entry' }];
      this.state = { ...start, points: [entry.at], entry: entry.name };
      return [];
    }
    if (this.choice.kind === 'road') {
      // On another road's end: carry on from there.
      for (const road of context.doc.roads) {
        if (context.locked.includes('roads') || context.hidden.includes('roads')) break;
        const first = road.points[0];
        const last = road.points.at(-1);
        const atStart = first !== undefined && distance(at, first) <= reach(context);
        if (atStart || (last && distance(at, last) <= reach(context))) {
          const points = atStart ? [...road.points].reverse() : [...road.points];
          const corners = (road.corners ?? []).map((c) => (atStart ? road.points.length - 1 - c : c));
          this.state = { ...start, points, corners, continues: { id: road.id, atStart } };
          return [{ kind: 'status', text: `Continuing ${road.name || road.id}` }];
        }
      }
    }
    const junction = this.junction(at, onVertex, context, undefined);
    this.state = { ...start, points: [junction.at], doc: junction.doc };
    return [];
  }

  /** A road point on another road's body becomes a point of that road too. */
  private junction(at: Point, onVertex: boolean, context: EditorContext, own: string | undefined): { at: Point; doc: Doc } {
    const point = snapped(at, context).at;
    if (this.choice.kind !== 'road' || onVertex) return { at: point, doc: context.doc };
    const hit = pick(context.doc, at, context, ['roads']);
    const road = hit && hit.id !== own ? findFeature(context.doc, 'roads', hit.id) : undefined;
    if (!road || !hit) return { at: point, doc: context.doc };
    const curve = closestOnLine(at, outline('roads', road, context.flatten), false);
    if (!curve) return { at: point, doc: context.doc };
    const on = snapVertex(curve.at);
    const raw = closestOnLine(on, road.points, false);
    return { at: on, doc: insertVertex(context.doc, hit, (raw?.segment ?? 0) + 1, on) };
  }

  private width(context: EditorContext): number {
    const c = this.choice;
    if (c.kind === 'road') return roadWidth({ class: c.roadClass }, context.style);
    if (c.kind === 'line') return LINE_WIDTH[c.lineKind] ?? 2;
    return 0;
  }

  private finish(): Effect[] {
    const s = this.state;
    this.state = { kind: 'idle' };
    if (s.kind !== 'drawing') return [];
    const points = s.points.filter((p, i) => i === 0 || distance(p, s.points[i - 1] ?? p) > 0);
    const needed = this.ring ? 3 : 2;
    if (points.length < needed) return [{ kind: 'status', text: `A ${this.noun()} needs ${needed} points` }];
    const corners = s.corners.filter((c) => c < points.length);
    const base = s.doc;
    if (s.continues) {
      const road = featureAt(base, { list: 'roads', id: s.continues.id });
      if (!road || !('class' in road)) return [];
      const n = points.length;
      const ordered = s.continues.atStart ? [...points].reverse() : points;
      const flipped = s.continues.atStart ? corners.map((c) => n - 1 - c) : corners;
      const next: Road = { ...road, points: ordered };
      if (flipped.length > 0) next.corners = flipped.sort((a, b) => a - b);
      else delete next.corners;
      return [edit(replaceFeature(base, 'roads', next), 'Extend road'), { kind: 'select', selection: [{ list: 'roads', id: road.id }] }];
    }
    const id = nextId(base, this.list);
    const key: FeatureKey = { list: this.list, id };
    const shape = corners.length > 0 ? { points, smooth: true, corners } : { points, smooth: true };
    const c = this.choice;
    let doc: Doc;
    switch (c.kind) {
      case 'road':
        doc = addFeature(base, 'roads', { id, class: c.roadClass, ...shape } satisfies Road);
        break;
      case 'line':
        doc = addFeature(base, 'lines', { id, kind: c.lineKind, width: LINE_WIDTH[c.lineKind] ?? 2, ...shape } satisfies Line);
        break;
      case 'area':
        doc = addFeature(base, 'areas', { id, kind: c.areaKind, ...shape } satisfies Area);
        break;
      case 'hill':
        doc = addFeature(base, 'hills', { id, height: HILL_HEIGHT, ...shape } satisfies Hill);
        break;
      case 'approach':
        doc = addFeature(base, 'approaches', { id, entry: s.entry, ...shape } satisfies Approach);
        break;
    }
    return [edit(doc, `New ${this.noun()}`), { kind: 'select', selection: [key] }];
  }

  private noun(): string {
    const c = this.choice;
    switch (c.kind) {
      case 'road':
        return 'road';
      case 'line':
        return c.lineKind;
      case 'area':
        return `${c.areaKind} area`;
      case 'hill':
        return 'hill';
      case 'approach':
        return 'approach';
    }
  }
}
