import { describe, expect, it } from 'vitest';
import type { Flatten, Rect } from '../../bridge/mapSource';
import type { Doc, Point } from '../doc/doc';
import { newMap } from '../doc/newMap';
import { MeasureTool } from './MeasureTool';
import { PathTool } from './PathTool';
import { PlaceTool } from './PlaceTool';
import { cellRect, RectTool } from './RectTool';
import { SelectTool } from './SelectTool';
import { SplitTool } from './SplitTool';
import { mergeSectors } from './sectors';
import { type EditorContext, type EditorTool, type Effect, type Modifiers, NO_MODIFIERS } from './Tool';

/** Straight segments: what `flattenPath` gives for a path that isn't smooth. */
const straight: Flatten = (points) => [...points];

const STYLE: EditorContext['style'] = {
  areaKinds: ['forest', 'water', 'field'],
  lineKinds: ['river', 'stream', 'hedgerow'],
  roadClasses: { primary: { lanes: 2 }, secondary: { lanes: 2 }, track: { lanes: 1, width: 3 } },
  laneWidth: 2.5,
  shoulder: 0.5,
  labelKinds: ['place', 'water'],
  minSide: 4,
};

/** A 200 × 100 m map at 1 px per meter (so "near" is 8 m); the compiler proposes a bridge
 * over a river from x 90 to 110. */
function context(doc: Doc, extra: Partial<EditorContext> = {}): EditorContext {
  const proposeBridge = (p: Point): Rect | string => (p[0] >= 90 && p[0] < 110 ? [90, 48, 20, 6] : 'Click a road where it crosses water');
  const templates = { list: [], selected: undefined, aspects: {} };
  return { doc, selection: [], vertex: undefined, zoom: 1, flatten: straight, style: STYLE, hidden: [], locked: [], proposeBridge, ranges: [{ name: 'Rifle', range: 60 }], templates, mission: undefined, ...extra };
}

const MAP = newMap('Test', 200, 100, 100);

/** Applies a tool's effects the way the editor does; returns the document and selection. */
function play(tool: EditorTool, start: EditorContext, steps: ((t: EditorTool, c: EditorContext) => Effect[])[]): { ctx: EditorContext; effects: Effect[] } {
  let ctx = start;
  const all: Effect[] = [];
  for (const step of steps) {
    for (const e of step(tool, ctx)) {
      all.push(e);
      if (e.kind === 'edit') ctx = { ...ctx, doc: e.doc };
      if (e.kind === 'select') ctx = { ...ctx, selection: e.selection, vertex: undefined };
      if (e.kind === 'vertex') ctx = { ...ctx, vertex: e.vertex };
    }
  }
  return { ctx, effects: all };
}

const mods = (m: Partial<Modifiers> = {}): Modifiers => ({ ...NO_MODIFIERS, ...m });
const click = (x: number, y: number, m: Partial<Modifiers> = {}) => (t: EditorTool, c: EditorContext) => [
  ...t.down([x, y], c, mods(m)),
  ...t.up([x, y], c, mods(m)),
];
const drag = (from: Point, to: Point) => (t: EditorTool, c: EditorContext) => {
  const out = [...t.down(from, c, mods())];
  const mid: Point = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
  out.push(...t.move(mid, c, mods()));
  return out;
};
const moveTo = (to: Point) => (t: EditorTool, c: EditorContext) => t.move(to, c, mods());
const release = (at: Point) => (t: EditorTool, c: EditorContext) => t.up(at, c, mods());
const press = (key: string, m: Partial<Modifiers> = {}) => (t: EditorTool, c: EditorContext) => t.key(key, c, mods(m));

describe('PathTool', () => {
  it('draws a road through the clicked points, sharp where Alt was held, on Enter', () => {
    const { ctx } = play(new PathTool({ kind: 'road', roadClass: 'secondary' }), context(MAP), [
      click(10.2, 50.1),
      click(60, 40, { alt: true }),
      click(80, 52),
      press('Enter'),
    ]);
    expect(ctx.doc.roads).toEqual([{ id: 'r1', class: 'secondary', points: [[10, 50], [60, 40], [80, 52]], smooth: true, corners: [1] }]);
    expect(ctx.selection).toEqual([{ list: 'roads', id: 'r1' }]);
  });

  it('finishes on a double click and cancels on Escape', () => {
    const tool = new PathTool({ kind: 'line', lineKind: 'hedgerow' });
    const done = play(tool, context(MAP), [click(10, 10), click(40, 10), click(40, 10, { clicks: 2 })]);
    expect(done.ctx.doc.lines).toEqual([{ id: 'l1', kind: 'hedgerow', width: 2, points: [[10, 10], [40, 10]], smooth: true }]);
    const cancelled = play(tool, context(MAP), [click(10, 10), click(40, 10), press('Escape'), press('Enter')]);
    expect(cancelled.ctx.doc.lines).toEqual([]);
    const idle = play(tool, context(MAP), [press('Escape')]);
    expect(idle.effects).toEqual([{ kind: 'tool', tool: { kind: 'select' } }]);
  });

  it('closes an outline on its first point and refuses one with too few points', () => {
    const tool = new PathTool({ kind: 'area', areaKind: 'forest' });
    const two = play(tool, context(MAP), [click(10, 10), click(40, 10), press('Enter')]);
    expect(two.ctx.doc.areas).toEqual([]);
    expect(two.effects).toContainEqual({ kind: 'status', text: 'A forest area needs 3 points' });
    const closed = play(tool, context(MAP), [click(10, 10), click(40, 10), click(40, 40), click(11, 11)]);
    expect(closed.ctx.doc.areas).toEqual([{ id: 'a1', kind: 'forest', points: [[10, 10], [40, 10], [40, 40]], smooth: true }]);
  });

  it('turns a freehand drag into a few smooth points', () => {
    const tool = new PathTool({ kind: 'hill' });
    const circle = Array.from({ length: 40 }, (_, i): Point => [100 + 30 * Math.cos((i / 40) * 2 * Math.PI), 50 + 30 * Math.sin((i / 40) * 2 * Math.PI)]);
    const steps = [(t: EditorTool, c: EditorContext) => t.down(circle[0] ?? [0, 0], c, mods()), ...circle.slice(1).map((p) => moveTo(p)), release([130, 50])];
    const { ctx } = play(tool, context(MAP), steps);
    const hill = ctx.doc.hills[0];
    expect(hill?.height).toBe(10);
    expect(hill?.points.length).toBeGreaterThanOrEqual(6);
    expect(hill?.points.length).toBeLessThan(20);
  });

  it('continues a road from its end', () => {
    const road = { id: 'r1', class: 'secondary', points: [[10, 50], [40, 50]] as Point[], smooth: true };
    const { ctx } = play(new PathTool({ kind: 'road', roadClass: 'primary' }), context({ ...MAP, roads: [road] }), [click(41, 51), click(70, 60), press('Enter')]);
    expect(ctx.doc.roads).toEqual([{ ...road, points: [[10, 50], [40, 50], [70, 60]] }]);
  });

  it('continues a road from its start, keeping its direction', () => {
    const road = { id: 'r1', class: 'secondary', points: [[10, 50], [40, 50]] as Point[], smooth: true };
    const { ctx } = play(new PathTool({ kind: 'road', roadClass: 'primary' }), context({ ...MAP, roads: [road] }), [click(10, 50), click(0, 30), press('Enter')]);
    expect(ctx.doc.roads[0]?.points).toEqual([[0, 30], [10, 50], [40, 50]]);
  });

  it('makes a junction where a road is clicked on another road', () => {
    const main = { id: 'r1', class: 'secondary', points: [[0, 50], [100, 50]] as Point[], smooth: true };
    const { ctx } = play(new PathTool({ kind: 'road', roadClass: 'track' }), context({ ...MAP, roads: [main] }), [click(50, 10), click(50.2, 51), press('Enter')]);
    expect(ctx.doc.roads[0]?.points).toEqual([[0, 50], [50, 50], [100, 50]]);
    expect(ctx.doc.roads[1]?.points).toEqual([[50, 10], [50, 50]]);
  });

  it('starts an approach at an entry and names it', () => {
    const tool = new PathTool({ kind: 'approach' });
    const nowhere = play(tool, context(MAP), [click(50, 50)]);
    expect(nowhere.effects).toContainEqual({ kind: 'status', text: 'Start an approach at an entry' });
    const { ctx } = play(new PathTool({ kind: 'approach' }), context(MAP), [click(196, 52), click(120, 50), press('Enter')]);
    expect(ctx.doc.approaches).toEqual([{ id: 'ap1', entry: 'East edge', points: [[199, 51], [120, 50]], smooth: true }]);
  });
});

describe('SelectTool', () => {
  const road = { id: 'r1', class: 'secondary', points: [[10, 50], [60, 50], [110, 50]] as Point[], smooth: true };
  const house = { id: 'b1', name: 'House 1', rect: [20, 10, 10, 8] as [number, number, number, number] };
  const doc: Doc = { ...MAP, roads: [road], buildings: [house] };

  it('picks what is under the click, adds with Shift, and clears on empty ground', () => {
    const one = play(new SelectTool(), context(doc), [click(25, 14)]);
    expect(one.ctx.selection).toEqual([{ list: 'buildings', id: 'b1' }]);
    const two = play(new SelectTool(), one.ctx, [click(80, 51, { shift: true })]);
    expect(two.ctx.selection).toEqual([
      { list: 'buildings', id: 'b1' },
      { list: 'roads', id: 'r1' },
    ]);
    // Open ground is in a sector: it's picked while sectors are shown.
    const sector = play(new SelectTool(), two.ctx, [click(150, 90)]);
    expect(sector.ctx.selection).toEqual([{ list: 'sectors', id: 's1' }]);
    const none = play(new SelectTool(), { ...two.ctx, hidden: ['sectors'] }, [click(150, 90)]);
    expect(none.ctx.selection).toEqual([]);
  });

  it('moves the selection by a drag, as one undo step', () => {
    const { ctx, effects } = play(new SelectTool(), context(doc), [drag([25, 14], [35, 24]), moveTo([35.2, 24.1]), release([35.2, 24.1])]);
    expect(ctx.doc.buildings[0]?.rect).toEqual([30, 20, 10, 8]);
    const groups = new Set(effects.flatMap((e) => (e.kind === 'edit' ? [e.group] : [])));
    expect(groups.size).toBe(1);
  });

  it('drags a point of the selected road, snapping to another feature', () => {
    const selected = context(doc, { selection: [{ list: 'roads', id: 'r1' }] });
    const { ctx } = play(new SelectTool(), selected, [drag([60, 50], [30, 20]), moveTo([31, 19]), release([31, 19])]);
    expect(ctx.doc.roads[0]?.points[1]).toEqual([30, 18]);
  });

  it('adds a point at a segment middle, removes the picked point with Delete, and toggles a corner with Alt', () => {
    const selected = context(doc, { selection: [{ list: 'roads', id: 'r1' }] });
    const added = play(new SelectTool(), selected, [click(35, 50)]);
    expect(added.ctx.doc.roads[0]?.points).toEqual([[10, 50], [35, 50], [60, 50], [110, 50]]);
    expect(added.ctx.vertex).toEqual({ key: { list: 'roads', id: 'r1' }, index: 1 });
    const removed = play(new SelectTool(), added.ctx, [press('Delete')]);
    expect(removed.ctx.doc.roads[0]?.points).toEqual(road.points);
    const corner = play(new SelectTool(), selected, [click(60, 50, { alt: true })]);
    expect(corner.ctx.doc.roads[0]?.corners).toEqual([1]);
  });

  it('widens a road by whole lanes when its edge is dragged', () => {
    const selected = context(doc, { selection: [{ list: 'roads', id: 'r1' }], zoom: 4 });
    // 2 lanes of 2.5 m and two 0.5 m shoulders: 6 m, so the edge is 3 m from the middle.
    const { ctx } = play(new SelectTool(), selected, [drag([80, 53], [80, 60]), moveTo([80, 59.5]), release([80, 59.5])]);
    expect(ctx.doc.roads[0]?.lanes).toBe(4);
  });

  it('resizes a building by its corner, on the cell grid', () => {
    const selected = context(doc, { selection: [{ list: 'buildings', id: 'b1' }] });
    const { ctx } = play(new SelectTool(), selected, [drag([30, 18], [41, 25]), moveTo([41, 25]), release([41, 25])]);
    expect(ctx.doc.buildings[0]?.rect).toEqual([20, 10, 22, 16]);
  });

  it('deletes and duplicates the selection, and leaves locked lists alone', () => {
    const selected = context(doc, { selection: [{ list: 'buildings', id: 'b1' }] });
    const copy = play(new SelectTool(), selected, [press('d', { ctrl: true })]);
    expect(copy.ctx.doc.buildings).toEqual([house, { id: 'b2', name: 'House 2', rect: [30, 20, 10, 8] }]);
    expect(copy.ctx.selection).toEqual([{ list: 'buildings', id: 'b2' }]);
    const gone = play(new SelectTool(), selected, [press('Delete')]);
    expect(gone.ctx.doc.buildings).toEqual([]);
    // A locked building can't be picked: the click goes through to the sector under it.
    const locked = play(new SelectTool(), context(doc, { locked: ['buildings'] }), [click(25, 14)]);
    expect(locked.ctx.selection).toEqual([{ list: 'sectors', id: 's1' }]);
  });
});

describe('RectTool', () => {
  it('snaps a drag to the cells it covers', () => {
    expect(cellRect([21, 9], [10.5, 3], 2)).toEqual([10, 2, 12, 8]);
  });

  it('adds a building from a drag, refuses a thin one, and places a house on a click', () => {
    const tool = new RectTool({ kind: 'building' });
    const dragged = play(tool, context(MAP), [drag([10, 10], [21, 19]), release([21, 19])]);
    expect(dragged.ctx.doc.buildings).toEqual([{ id: 'b1', name: 'House 1', rect: [10, 10, 12, 10] }]);
    const thin = play(tool, context(MAP), [drag([10, 10], [40, 12]), release([40, 12])]);
    expect(thin.effects).toContainEqual({ kind: 'status', text: 'At least 4 m a side' });
    const clicked = play(tool, context(MAP), [click(50, 50)]);
    expect(clicked.ctx.doc.buildings[0]?.rect).toEqual([46, 46, 10, 8]);
  });

  it('places the bridge the compiler proposes where a road crosses water', () => {
    const ctx = context(MAP);
    const { ctx: after } = play(new RectTool({ kind: 'bridge' }), ctx, [click(100, 52)]);
    expect(after.doc.bridges).toEqual([{ id: 'x1', name: 'Bridge 1', rect: [90, 48, 20, 6] }]);
    const missed = play(new RectTool({ kind: 'bridge' }), ctx, [click(50, 52)]);
    expect(missed.effects).toEqual([{ kind: 'status', text: 'Click a road where it crosses water' }]);
  });
});

describe('PlaceTool', () => {
  it('adds named points and labels, and drags an existing one', () => {
    const entry = play(new PlaceTool({ kind: 'point', pointKind: 'entry' }), context(MAP), [click(0.8, 30.2)]);
    expect(entry.ctx.doc.points.at(-1)).toEqual({ id: 'p3', kind: 'entry', name: 'Entry 1', at: [1, 30] });
    const moved = play(new PlaceTool({ kind: 'point', pointKind: 'rally' }), context(MAP), [drag([101, 51], [120, 60]), moveTo([120, 60]), release([120, 60])]);
    expect(moved.ctx.doc.points[1]?.at).toEqual([120, 60]);
    const label = play(new PlaceTool({ kind: 'label' }), context(MAP), [click(30, 30)]);
    expect(label.ctx.doc.labels).toEqual([{ id: 't1', kind: 'place', text: 'Label', at: [30, 30] }]);
  });
});

describe('sectors', () => {
  it('splits a sector along a cut and gives the new piece a rally point', () => {
    const { ctx } = play(new SplitTool(), context(MAP), [click(100, -10), click(100, 110), press('Enter')]);
    const [west, east] = ctx.doc.sectors;
    expect(west).toEqual({ id: 's1', name: 'Whole map', points: [[100, 0], [100, 100], [0, 100], [0, 0]] });
    expect(east).toEqual({ id: 's2', name: 'Sector 1', points: [[100, 100], [100, 0], [200, 0], [200, 100]] });
    // The old rally point lies in the east piece; the west one gets its own.
    expect(ctx.doc.points.filter((p) => p.kind === 'rally')).toEqual([
      { id: 'p2', kind: 'rally', name: 'Centre', at: [101, 51] },
      { id: 'p3', kind: 'rally', name: 'Whole map rally', at: [50, 50] },
    ]);
    expect(ctx.selection).toHaveLength(2);
  });

  it('refuses a cut that does not cross a sector', () => {
    const { effects } = play(new SplitTool(), context(MAP), [click(50, 50), click(60, 60), press('Enter')]);
    expect(effects).toContainEqual({ kind: 'status', text: 'Draw the cut across a sector, from one edge to another' });
  });

  it('merges two sectors that share an edge back into one, keeping one rally point', () => {
    const { ctx } = play(new SplitTool(), context(MAP), [click(100, -10), click(100, 110), press('Enter')]);
    const merged = mergeSectors(ctx.doc, 's1', 's2', straight);
    if (typeof merged === 'string') throw new Error(merged);
    expect(merged.sectors).toHaveLength(1);
    const [only] = merged.sectors;
    expect(new Set(only?.points.map((p) => p.join()))).toEqual(new Set(['0,0', '200,0', '200,100', '0,100', '100,0', '100,100']));
    expect(merged.points.filter((p) => p.kind === 'rally')).toHaveLength(1);
    const apart = { ...MAP, sectors: [...MAP.sectors, { id: 's9', name: 'Far', points: [[300, 300], [310, 300], [310, 310]] as Point[] }] };
    expect(mergeSectors(apart, 's1', 's9', straight)).toBe('Only sectors that share an edge can be merged');
  });
});

describe('MeasureTool', () => {
  it('reports the distance and draws the weapons rings', () => {
    const tool = new MeasureTool();
    const { effects } = play(tool, context(MAP), [drag([0.2, 0.2], [30, 40]), moveTo([30, 40])]);
    expect(effects.at(-1)).toEqual({ kind: 'status', text: '50 m' });
    expect(tool.sketches(context(MAP))).toEqual([{ kind: 'measure', from: [0, 0], to: [30, 40], rings: [{ name: 'Rifle', range: 60 }] }]);
  });
});
