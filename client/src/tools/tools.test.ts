import { describe, expect, it } from 'vitest';
import type { DestructibleDef } from '../bridge/protocol';
import { Side, type SquadView } from '../bridge/snapshot';
import { DemolishTool } from './DemolishTool';
import { destructibleAt, nearestSquad } from './hitTest';
import { MoveSquadTool } from './MoveSquadTool';
import type { ToolContext } from './Tool';

function squad(index: number, x: number, y: number): SquadView {
  const at = { x, y };
  return {
    ref: { index, version: 1 },
    side: Side.Attacker,
    unit: 0,
    centroid: at,
    status: 'holding',
    target: at,
    alive: 4,
    suppression: 0,
    morale: 1,
  };
}

const BRIDGE: DestructibleDef = { kind: 'bridge', name: 'Town bridge', area: { x: 10, y: 5, width: 4, height: 2 }, hp: 100 };
const HOUSE: DestructibleDef = { kind: 'building', name: 'House', area: { x: 20, y: 20, width: 2, height: 2 }, hp: 50, capacity: 4 };

const CONTEXT: ToolContext = {
  squads: [squad(1, 10, 10), squad(2, 30, 10)],
  destructibles: [BRIDGE, HOUSE],
  destroyed: [false, false],
  cellSize: 2,
  catalog: { units: [], weapons: [], movementClasses: [], sightGrid: { width: 1, height: 1, cellSize: 4 } },
};

describe('hitTest', () => {
  it('picks the nearest squad within reach', () => {
    expect(nearestSquad(CONTEXT.squads, { x: 18, y: 10 })?.ref.index).toBe(1);
    expect(nearestSquad(CONTEXT.squads, { x: 22, y: 10 })?.ref.index).toBe(2);
    expect(nearestSquad(CONTEXT.squads, { x: 20, y: 40 })).toBeUndefined();
  });

  it('finds the destructible under a point', () => {
    expect(destructibleAt(CONTEXT.destructibles, 2, { x: 21, y: 11 })).toBe(0);
    expect(destructibleAt(CONTEXT.destructibles, 2, { x: 27.9, y: 13.9 })).toBe(0);
    expect(destructibleAt(CONTEXT.destructibles, 2, { x: 28, y: 11 })).toBeUndefined();
    expect(destructibleAt(CONTEXT.destructibles, 2, { x: 41, y: 41 })).toBe(1);
  });
});

describe('MoveSquadTool', () => {
  it('drops a selection that is no longer in the picture', () => {
    const tool = new MoveSquadTool();
    tool.onPointerDown({ x: 10, y: 10 }, CONTEXT);
    expect(tool.preview().selected?.index).toBe(1);
    tool.update(CONTEXT);
    expect(tool.preview().selected?.index).toBe(1);
    tool.update({ ...CONTEXT, squads: [squad(2, 30, 10)] });
    expect(tool.preview().selected).toBeUndefined();
  });

  it('selects a squad, then orders it to the next click', () => {
    const tool = new MoveSquadTool();
    expect(tool.onPointerDown({ x: 31, y: 11 }, CONTEXT)).toEqual([]);
    expect(tool.preview().selected).toEqual({ index: 2, version: 1 });
    expect(tool.onPointerDown({ x: 100, y: 80 }, CONTEXT)).toEqual([
      { player: 0, order: { kind: 'debugMoveSquad', squad: { index: 2, version: 1 }, to: { x: 100, y: 80 } } },
    ]);
  });

  it('sends a garrison order for a click on a standing building, and an assault on Shift', () => {
    const tool = new MoveSquadTool();
    tool.onPointerDown({ x: 31, y: 11 }, CONTEXT);
    const squad = { index: 2, version: 1 };
    // The house covers cells (20–21, 20–21): 40–44 m.
    expect(tool.onPointerDown({ x: 41, y: 41 }, CONTEXT)).toEqual([{ player: 0, order: { kind: 'debugGarrison', squad, building: 1 } }]);
    expect(tool.onPointerDown({ x: 100, y: 80 }, CONTEXT, { shift: true })).toEqual([
      { player: 0, order: { kind: 'debugAssault', squad, to: { x: 100, y: 80 } } },
    ]);
    // A building that's rubble is just ground to move to.
    const rubble = { ...CONTEXT, destroyed: [false, true] };
    expect(tool.onPointerDown({ x: 41, y: 41 }, rubble)[0]?.order.kind).toBe('debugMoveSquad');
  });

  it('does nothing on empty ground without a selection, and Escape deselects', () => {
    const tool = new MoveSquadTool();
    expect(tool.onPointerDown({ x: 100, y: 80 }, CONTEXT)).toEqual([]);
    tool.onPointerDown({ x: 10, y: 10 }, CONTEXT);
    tool.onKey('Escape');
    expect(tool.preview().selected).toBeUndefined();
    expect(tool.onPointerDown({ x: 100, y: 80 }, CONTEXT)).toEqual([]);
  });
});

describe('DemolishTool', () => {
  it('blows up the destructible under the click, by index', () => {
    const tool = new DemolishTool();
    expect(tool.onPointerDown({ x: 41, y: 41 }, CONTEXT)).toEqual([{ player: 0, order: { kind: 'debugDemolish', target: 1 } }]);
    expect(tool.onPointerDown({ x: 1, y: 1 }, CONTEXT)).toEqual([]);
  });
});
