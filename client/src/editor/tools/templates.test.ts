import { describe, expect, it } from 'vitest';
import type { Flatten } from '../../bridge/mapSource';
import type { Doc, Point } from '../doc/doc';
import { newMap } from '../doc/newMap';
import type { Templates } from '../doc/store';
import { contains, corners, imageName, parseTemplates, placed, scaledByTwoPoints, type Template, templatesText } from '../doc/templates';
import { SightTool } from './SightTool';
import { TemplateTool } from './TemplateTool';
import { type EditorContext, type EditorTool, type Effect, NO_MODIFIERS } from './Tool';

const straight: Flatten = (points) => [...points];
const MAP = newMap('Test', 200, 100, 100);
const IMAGE: Template = { id: 't1', file: 'photo.png', at: [0, 0], width: 100, angle: 0, opacity: 0.5, shown: true, locked: false };

function context(templates: Partial<Templates> = {}, doc: Doc = MAP): EditorContext {
  return {
    doc,
    selection: [],
    vertex: undefined,
    zoom: 1,
    flatten: straight,
    style: { areaKinds: [], lineKinds: [], roadClasses: {}, laneWidth: 2.5, shoulder: 0.5, labelKinds: [], minSide: 4 },
    hidden: [],
    locked: [],
    proposeBridge: () => 'none',
    ranges: [],
    templates: { list: [IMAGE], selected: undefined, aspects: { 'photo.png': 0.5 }, ...templates },
    mission: undefined,
  };
}

/** The templates the effects leave, and the effects. */
function templatesAfter(effects: Effect[]): Template[] | undefined {
  const last = effects.filter((e) => e.kind === 'templates').at(-1);
  return last?.kind === 'templates' ? [...last.templates.list] : undefined;
}

describe('templates', () => {
  it('lie with their corner at `at`, turned about it, as tall as their aspect', () => {
    const turned = { ...IMAGE, angle: 90 };
    const cs = corners(turned, 0.5);
    expect(cs[1]?.map((v) => Math.round(v))).toEqual([0, 100]);
    expect(contains(IMAGE, 0.5, [50, 49])).toBe(true);
    expect(contains(IMAGE, 0.5, [50, 51])).toBe(false);
  });

  it('scale by two points about the first', () => {
    const scaled = scaledByTwoPoints(IMAGE, [10, 10], [20, 10], 50);
    expect(scaled).toMatchObject({ width: 500, at: [-40, -40] });
    expect(scaledByTwoPoints(IMAGE, [10, 10], [10, 10], 50)).toBe('Click two different points');
  });

  it('are placed in the view as wide as the map, and their sidecar reads back', () => {
    const t = placed('t2', 'a.png', [100, 50], 200, 0.5);
    expect(t).toMatchObject({ at: [0, 0], width: 200, opacity: 0.5, shown: true });
    expect(parseTemplates(templatesText([t]))).toEqual([t]);
    expect(parseTemplates('{ "templates": [{ "id": 3 }] }')).toEqual([]);
    expect(imageName('My Photo.JPEG', ['my-photo.jpg'])).toBe('my-photo-2.jpg');
  });
});

describe('TemplateTool', () => {
  const down = (tool: EditorTool, at: Point, c: EditorContext) => tool.down(at, c, NO_MODIFIERS);

  it('moves a template by dragging it, and saves at the end of the drag', () => {
    const tool: EditorTool = new TemplateTool({ kind: 'template', step: 'arrange' });
    const c = context();
    const picked = down(tool, [50, 25], c);
    expect(picked).toContainEqual(expect.objectContaining({ kind: 'templates', save: false }));
    const moved = tool.move([60, 35], context({ selected: 't1' }), NO_MODIFIERS);
    expect(templatesAfter(moved)?.[0]?.at).toEqual([10, 10]);
    const after = context({ selected: 't1', list: templatesAfter(moved) ?? [] });
    expect(tool.up([60, 35], after, NO_MODIFIERS)).toContainEqual(expect.objectContaining({ kind: 'templates', save: true }));
  });

  it('scales the picked template from a corner, its aspect kept and the opposite corner still', () => {
    const tool: EditorTool = new TemplateTool({ kind: 'template', step: 'arrange' });
    const c = context({ selected: 't1' });
    expect(down(tool, [100, 50], c)).toEqual([]);
    const scaled = templatesAfter(tool.move([50, 25], c, NO_MODIFIERS));
    expect(scaled?.[0]).toMatchObject({ at: [0, 0], width: 50 });
  });

  it('marks two points and asks for their distance', () => {
    const tool: EditorTool = new TemplateTool({ kind: 'template', step: 'twoPoints' });
    const c = context({ selected: 't1' });
    expect(down(tool, [10, 10], c)).toEqual([{ kind: 'status', text: 'Click the second point' }]);
    expect(down(tool, [30, 10], c)).toEqual([
      { kind: 'askDistance', template: 't1', a: [10, 10], b: [30, 10] },
      { kind: 'tool', tool: { kind: 'template', step: 'arrange' } },
    ]);
  });

  it('leaves locked and hidden templates alone', () => {
    const tool: EditorTool = new TemplateTool({ kind: 'template', step: 'arrange' });
    expect(down(tool, [50, 25], context({ list: [{ ...IMAGE, locked: true }] }))).toEqual([]);
    expect(down(tool, [50, 25], context({ list: [{ ...IMAGE, shown: false }] }))).toEqual([]);
  });
});

describe('SightTool', () => {
  it('shades what the eye under the pointer sees while it is held', () => {
    const tool: EditorTool = new SightTool({ kind: 'sight', range: 140 });
    const asked: [Point, number][] = [];
    const c: EditorContext = {
      ...context(),
      sightFrom: (at, range) => {
        asked.push([at, range]);
        return { cell: 4, cells: [1, 2, 3, 4] };
      },
    };
    tool.down([10, 20], c, NO_MODIFIERS);
    tool.move([12, 20], c, NO_MODIFIERS);
    expect(tool.sketches(c)).toEqual([{ kind: 'sight', eye: [12, 20], range: 140, cell: 4, cells: [1, 2, 3, 4] }]);
    expect(asked).toEqual([[[12, 20], 140]]);
    expect(tool.down([0, 0], context(), NO_MODIFIERS)).toEqual([{ kind: 'status', text: 'Sight needs a map that builds' }]);
  });
});
