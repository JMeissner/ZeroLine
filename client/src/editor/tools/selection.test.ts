import { describe, expect, it } from 'vitest';
import type { Flatten } from '../../bridge/mapSource';
import { clipboardFeatures, pasteFeatures } from '../doc/clipboard';
import type { Doc, FeatureKey, Point } from '../doc/doc';
import { rotateFeatures, scaleFeatures } from '../doc/edits';
import { newMap } from '../doc/newMap';
import { SelectTool } from './SelectTool';
import { type EditorContext, type Effect, type Modifiers, NO_MODIFIERS } from './Tool';

const straight: Flatten = (points) => [...points];

/** Two houses and a wood on a 200 × 100 m map. */
const DOC: Doc = {
  ...newMap('Test', 200, 100, 100),
  buildings: [
    { id: 'b1', name: 'Inn', rect: [10, 10, 10, 8] },
    { id: 'b2', name: 'Barn', rect: [30, 10, 8, 8] },
  ],
  areas: [{ id: 'a1', kind: 'forest', points: [[60, 60], [80, 60], [80, 80]] }],
};

function context(doc: Doc, selection: FeatureKey[] = [], extra: Partial<EditorContext> = {}): EditorContext {
  return {
    doc,
    selection,
    vertex: undefined,
    zoom: 1,
    flatten: straight,
    style: { areaKinds: ['forest'], lineKinds: [], roadClasses: {}, laneWidth: 2.5, shoulder: 0.5, labelKinds: [], minSide: 4 },
    hidden: [],
    locked: [],
    proposeBridge: () => 'none',
    ranges: [],
    templates: { list: [], selected: undefined, aspects: {} },
    mission: undefined,
    ...extra,
  };
}

const mods = (m: Partial<Modifiers> = {}): Modifiers => ({ ...NO_MODIFIERS, ...m });

/** A press, a move and a release: what the tool says, and the context after. */
function gesture(tool: SelectTool, c: EditorContext, from: Point, to: Point, m: Partial<Modifiers> = {}): { effects: Effect[]; ctx: EditorContext } {
  let ctx = c;
  const effects: Effect[] = [];
  const take = (list: Effect[]) => {
    for (const e of list) {
      effects.push(e);
      if (e.kind === 'edit') ctx = { ...ctx, doc: e.doc };
      if (e.kind === 'select') ctx = { ...ctx, selection: e.selection };
    }
  };
  take(tool.down(from, ctx, mods(m)));
  take(tool.move(to, ctx, mods(m)));
  take(tool.up(to, ctx, mods(m)));
  return { effects, ctx };
}

describe('box select', () => {
  it('picks what lies wholly inside the box, and Alt what it touches', () => {
    const tool = new SelectTool();
    const inside = gesture(tool, context(DOC), [5, 5], [25, 25]);
    expect(inside.ctx.selection).toEqual([{ list: 'buildings', id: 'b1' }]);
    const touching = gesture(tool, context(DOC), [5, 5], [32, 25], { alt: true });
    expect(touching.ctx.selection).toEqual([
      { list: 'buildings', id: 'b1' },
      { list: 'buildings', id: 'b2' },
    ]);
  });

  it('adds with Shift, skips locked lists, and a click on empty ground clears', () => {
    const tool = new SelectTool();
    const added = gesture(tool, context(DOC, [{ list: 'areas', id: 'a1' }]), [5, 5], [25, 25], { shift: true });
    expect(added.ctx.selection).toHaveLength(2);
    const locked = gesture(tool, context(DOC, [], { locked: ['buildings'] }), [5, 5], [45, 25]);
    expect(locked.ctx.selection).toEqual([]);
    // Sectors cover the map: a click picks one, and with sectors hidden it clears.
    const sector = gesture(tool, context(DOC, [{ list: 'areas', id: 'a1' }]), [150, 50], [150, 50]);
    expect(sector.ctx.selection).toEqual([{ list: 'sectors', id: 's1' }]);
    const click = gesture(tool, context(DOC, [{ list: 'areas', id: 'a1' }], { hidden: ['sectors'] }), [150, 50], [150, 50]);
    expect(click.ctx.selection).toEqual([]);
  });
});

describe('the selection frame', () => {
  const both: FeatureKey[] = [
    { list: 'buildings', id: 'b1' },
    { list: 'buildings', id: 'b2' },
  ];

  it('scales from a corner about the opposite one, buildings staying on the grid', () => {
    const tool = new SelectTool();
    // The frame is x 10 to 38, y 10 to 18; drag its bottom-right corner to double it.
    const { ctx } = gesture(tool, context(DOC, both), [38, 18], [66, 26]);
    expect(ctx.doc.buildings.map((b) => b.rect)).toEqual([
      [10, 10, 20, 16],
      [50, 10, 16, 16],
    ]);
  });

  it('turns about the middle from the top handle, moving buildings but not turning them', () => {
    const tool = new SelectTool();
    // The turn handle is 24 m above the frame's top middle (24, 10) at 1 px per m.
    const { effects, ctx } = gesture(tool, context(DOC, both), [24, -14], [48, 14]);
    expect(effects.at(-1)).toMatchObject({ kind: 'edit', label: 'Turn 90°' });
    const [inn] = ctx.doc.buildings;
    expect(inn?.rect[2]).toBe(10);
    expect(inn?.rect).not.toEqual([10, 10, 10, 8]);
  });
});

describe('edits that scale, turn, copy and paste', () => {
  it('scale and turn the points of vector features', () => {
    const key: FeatureKey = { list: 'areas', id: 'a1' };
    expect(scaleFeatures(DOC, [key], [60, 60], 2, 1).areas[0]?.points).toEqual([
      [60, 60],
      [100, 60],
      [100, 80],
    ]);
    expect(rotateFeatures(DOC, [key], [60, 60], Math.PI / 2).areas[0]?.points).toEqual([
      [60, 60],
      [60, 80],
      [40, 80],
    ]);
  });

  it('paste copies centred at the pointer with fresh ids and free names, and leave sectors', () => {
    const copied = clipboardFeatures(DOC, [
      { list: 'buildings', id: 'b1' },
      { list: 'sectors', id: 's1' },
    ]);
    expect(copied).toMatchObject({ count: 1, skipped: 1 });
    const pasted = pasteFeatures(DOC, copied.text, [100, 50]);
    if (typeof pasted === 'string') throw new Error(pasted);
    const added = pasted.doc.buildings.at(-1);
    expect(added).toEqual({ id: 'b3', name: 'Inn 2', rect: [96, 46, 10, 8] });
    expect(pasted.keys).toEqual([{ list: 'buildings', id: 'b3' }]);
    expect(pasteFeatures(DOC, 'hello', [0, 0])).toBe('Nothing to paste');
  });
});
