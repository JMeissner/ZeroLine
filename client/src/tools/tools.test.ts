import { describe, expect, it } from 'vitest';
import type { Catalog, CatalogUnit, CatalogWeapon, DestructibleDef } from '../bridge/protocol';
import { Side, type SquadView, type StructureView, type ZoneView } from '../bridge/snapshot';
import { BuildTool } from './BuildTool';
import { DeployTool } from './DeployTool';
import { dragArea, footprintAt, isDrag, relocatedArea, splitArea } from './geometry';
import { SelectTool } from './SelectTool';
import { DemolishTool } from './DemolishTool';
import { destructibleAt, nearestSquad, squadsIn } from './hitTest';
import { TargetAbilityTool } from './TargetAbilityTool';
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
    post: { kind: 'none' },
  };
}

const BRIDGE: DestructibleDef = { kind: 'bridge', name: 'Town bridge', area: { x: 10, y: 5, width: 4, height: 2 }, hp: 100 };
const HOUSE: DestructibleDef = { kind: 'building', name: 'House', area: { x: 20, y: 20, width: 2, height: 2 }, hp: 50, capacity: 4 };

const CATALOG: Catalog = {
  units: [
    { id: 'rifle_squad', name: 'Rifle squad', squadSize: 10, radius: 0.4, movement: 0, health: 100, armor: 0, sight: 140, weapon: 0, garrison: true, wires: false, builds: false, mobility: { kind: 'mobile' }, crew: { kind: 'all' }, cost: 100, recruitCooldown: 10, speed: 1.4, nerve: 1, role: '', strong: [], weak: [] },
    { id: 'engineers', name: 'Engineers', squadSize: 6, radius: 0.4, movement: 0, health: 100, armor: 0, sight: 120, weapon: 0, garrison: true, wires: true, builds: true, mobility: { kind: 'mobile' }, crew: { kind: 'all' }, cost: 90, recruitCooldown: 10, speed: 1.4, nerve: 1, role: '', strong: [], weak: [] },
  ],
  weapons: [],
  movementClasses: [],
  structures: [
    { id: 'sandbags', name: 'Sandbag position', cost: 5, shape: { kind: 'line', length: { min: 2, default: 4, max: 30 } }, effect: { kind: 'ground', hp: 100 }, on: ['open'], role: '' },
    { id: 'at_mines', name: 'AT mines', cost: 60, shape: { kind: 'fixed', width: 6, height: 4 }, effect: { kind: 'mines', charges: 3, triggeredBy: [1] }, on: ['open'], role: '', work: 15 },
  ],
  abilities: [
    { id: 'artillery_barrage', name: 'Artillery barrage', cooldown: 45, target: { kind: 'area', radius: 25 }, look: 'shells', warning: 8, impacts: 16, revealSeconds: 0, stationSeconds: 0, approach: { kind: 'none' } },
    { id: 'air_strike', name: 'Air strike', cooldown: 90, target: { kind: 'line', length: 100, width: 10 }, look: 'bombs', warning: 6, impacts: 16, revealSeconds: 0, stationSeconds: 0, approach: { kind: 'none' } },
  ],
  aircraft: [],
  sightGrid: { width: 1, height: 1, cellSize: 4 },
  mission: {
    player: 'defender',
    budget: 1000,
    deploy: [0],
    units: [0],
    structures: [0],
    limits: [],
    unitLimits: [],
    maxSquads: 60,
    waves: 0,
    waveInterval: 60,
    abilities: {
      defender: { use: [0, 1], airEntries: [] },
      attacker: { use: [], airEntries: [] },
    },
  },
};

/** A 100 × 100 cell map of 2 m; the player deploys west of x = 50 cells (100 m). */
const CONTEXT: ToolContext = {
  squads: [squad(1, 10, 10), squad(2, 30, 10)],
  zones: [],
  structures: [],
  destructibles: [BRIDGE, HOUSE],
  destroyed: [false, false],
  cellSize: 2,
  mapWidth: 100,
  mapHeight: 100,
  catalog: CATALOG,
  player: Side.Defender,
  phase: 'prep',
  supplies: 1000,
  deployable: (x) => x < 50,
  abilities: [
    { def: 0, readyInTicks: 0, availability: 'ready', assetsReady: 0, assets: 0, ammo: undefined },
    { def: 1, readyInTicks: 0, availability: 'ready', assetsReady: 0, assets: 0, ammo: undefined },
  ],
  symbols: [],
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

describe('DemolishTool', () => {
  it('blows up the destructible under the click, by index', () => {
    const tool = new DemolishTool();
    expect(tool.onPointerDown({ x: 41, y: 41 }, CONTEXT)).toEqual([{ player: 0, order: { kind: 'debugDemolish', target: 1 } }]);
    expect(tool.onPointerDown({ x: 1, y: 1 }, CONTEXT)).toEqual([]);
  });
});

const ZONE: ZoneView = { ref: { index: 1, version: 1 }, area: { x: 5, y: 30, width: 10, height: 2 }, squads: 1 };
const SANDBAGS: StructureView = {
  ref: { index: 1, version: 1 },
  def: 0,
  side: Side.Defender,
  area: { x: 20, y: 40, width: 4, height: 1 },
  charges: 0,
  shape: { kind: 'line', from: { x: 20, y: 40 }, to: { x: 23, y: 40 }, first: 0, last: 3 },
  built: 4, progress: 0, asset: undefined, uses: [],
};
const OWN = { ...squad(7, 60, 120), side: Side.Defender };
const PREP: ToolContext = { ...CONTEXT, squads: [...CONTEXT.squads, OWN], zones: [ZONE], structures: [SANDBAGS] };

describe('geometry', () => {
  it('snaps a drag to the cells it covers, either way round, and clips it to the map', () => {
    expect(dragArea({ x: 21, y: 9 }, { x: 10.5, y: 3 }, 2, 100, 100)).toEqual({ x: 5, y: 1, width: 6, height: 4 });
    expect(dragArea({ x: 190, y: -4 }, { x: 250, y: 3 }, 2, 100, 100)).toEqual({ x: 95, y: 0, width: 5, height: 2 });
  });

  it('centers a footprint on the cell under the pointer', () => {
    expect(footprintAt({ x: 11, y: 11 }, 4, 1, 2)).toEqual({ x: 4, y: 5, width: 4, height: 1 });
    expect(footprintAt({ x: 11, y: 11 }, 1, 4, 2)).toEqual({ x: 5, y: 4, width: 1, height: 4 });
  });

  it('tells a drag from a click', () => {
    expect(isDrag({ x: 0, y: 0 }, { x: 2, y: 0 }, 2)).toBe(false);
    expect(isDrag({ x: 0, y: 0 }, { x: 3, y: 0 }, 2)).toBe(true);
  });

  it('centers a relocated zone on the cell under the pointer, inside the map', () => {
    const area = { x: 10, y: 10, width: 5, height: 2 };
    // As the sim's `relocate` test: cell (50, 10).
    expect(relocatedArea(area, { x: 101, y: 21 }, 2, 100, 100)).toEqual({ x: 48, y: 9, width: 5, height: 2 });
    expect(relocatedArea(area, { x: 1, y: 1 }, 2, 100, 100)).toEqual({ x: 0, y: 0, width: 5, height: 2 });
    expect(relocatedArea(area, { x: 199, y: 199 }, 2, 100, 100)).toEqual({ x: 95, y: 98, width: 5, height: 2 });
  });
});

describe('DeployTool', () => {
  it('sends one deploy with a new zone snapped to cells for a drag', () => {
    const tool = new DeployTool(0);
    tool.onPointerDown({ x: 11, y: 21 });
    tool.onPointerMove({ x: 31, y: 24 }, PREP);
    expect(tool.preview().shape).toEqual({ kind: 'zone', area: { x: 5, y: 10, width: 11, height: 3 }, hint: 'ok' });
    expect(tool.onPointerUp({ x: 31, y: 24 }, PREP)).toEqual([
      { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'newZone', area: { x: 5, y: 10, width: 11, height: 3 } } } },
    ]);
    expect(tool.preview().shape).toBeUndefined();
  });

  it('places the squad where it would stand, so its reach is shown: the pointer, a dragged zone’s middle', () => {
    const tool = new DeployTool(0);
    expect(tool.preview().placing).toBeUndefined();
    tool.onPointerMove({ x: 11, y: 21 }, PREP);
    expect(tool.preview().placing).toEqual({ kind: 'unit', unit: 0, at: { x: 11, y: 21 }, toward: undefined });
    tool.onPointerDown({ x: 11, y: 21 });
    tool.onPointerMove({ x: 31, y: 24 }, PREP);
    // The zone is cells 5–15 across and 10–12 down, of 2 m.
    expect(tool.preview().placing).toEqual({ kind: 'unit', unit: 0, at: { x: 21, y: 23 }, toward: undefined });
    tool.onKey('Escape');
    expect(tool.preview().placing).toBeUndefined();
  });

  it('sends a zone for a click in one, a building for a click on one, and treats a tiny drag as a click', () => {
    const tool = new DeployTool(0);
    tool.onPointerDown({ x: 20, y: 61 });
    tool.onPointerMove({ x: 21, y: 62 }, PREP);
    expect(tool.preview().shape).toBeUndefined();
    expect(tool.onPointerUp({ x: 21, y: 62 }, PREP)).toEqual([
      { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'zone', zone: ZONE.ref } } },
    ]);
    tool.onPointerDown({ x: 41, y: 41 });
    expect(tool.onPointerUp({ x: 41, y: 41 }, PREP)).toEqual([
      { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'building', building: 1 } } },
    ]);
    // A click on empty ground does nothing.
    tool.onPointerDown({ x: 150, y: 150 });
    expect(tool.onPointerUp({ x: 150, y: 150 }, PREP)).toEqual([]);
  });

  it('recruits in the assault: to a point, or a zone anywhere, and hints blocked only when it’s too dear', () => {
    const tool = new DeployTool(0, 'recruit');
    const context: ToolContext = { ...PREP, phase: 'assault' };
    tool.onPointerDown({ x: 150, y: 150 });
    expect(tool.onPointerUp({ x: 150, y: 150 }, context)).toEqual([{ player: 0, order: { kind: 'recruit', unit: 0, to: { kind: 'point', at: { x: 150, y: 150 } } } }]);
    tool.onPointerDown({ x: 150, y: 10 });
    tool.onPointerMove({ x: 158, y: 14 }, context);
    expect(tool.preview().shape).toMatchObject({ kind: 'zone', hint: 'ok' });
    tool.onPointerMove({ x: 158, y: 14 }, { ...context, supplies: 99 });
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    expect(tool.onPointerUp({ x: 158, y: 14 }, context)).toMatchObject([{ order: { kind: 'recruit', to: { kind: 'newZone' } } }]);
  });

  it('hints blocked outside the deployment area and when the budget is short', () => {
    const tool = new DeployTool(0);
    tool.onPointerDown({ x: 90, y: 10 });
    tool.onPointerMove({ x: 110, y: 14 }, PREP);
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    tool.onPointerMove({ x: 98, y: 14 }, PREP);
    expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
    tool.onPointerMove({ x: 98, y: 14 }, { ...PREP, supplies: 99 });
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
  });

  it('places an AT gun where the drag starts, facing the way it goes, its field of fire shown', () => {
    const gun: CatalogUnit = {
      ...CATALOG.units[0]!,
      id: 'at_gun',
      squadSize: 1,
      weapon: 0,
      cost: 150,
      mobility: { kind: 'emplaced', arc: 60, shield: 0.6 },
    };
    const weapon: CatalogWeapon = { id: 'at_gun', name: 'AT gun', range: 250, look: 'shell', damage: 600, interval: 5, penetration: 2, calibre: 'explosive', suppression: 0.4, picks: 'nearest', trajectory: { kind: 'direct' }, setUp: 0 };
    const context = { ...PREP, catalog: { ...CATALOG, units: [...CATALOG.units, gun], weapons: [weapon] } };
    const tool = new DeployTool(2);
    tool.onPointerDown({ x: 20, y: 20 });
    // Too short to face anywhere: nothing.
    tool.onPointerMove({ x: 20.2, y: 20 }, context);
    expect(tool.preview().shape).toBeUndefined();
    expect(tool.onPointerUp({ x: 20.2, y: 20 }, context)).toEqual([]);
    tool.onPointerDown({ x: 20, y: 20 });
    tool.onPointerMove({ x: 30, y: 20 }, context);
    expect(tool.preview().shape).toEqual({ kind: 'arc', center: { x: 20, y: 20 }, toward: { x: 30, y: 20 }, arc: 60, range: 250, hint: 'ok' });
    expect(tool.onPointerUp({ x: 30, y: 20 }, context)).toEqual([
      { player: 0, order: { kind: 'deploy', unit: 2, to: { kind: 'emplacement', at: { x: 20, y: 20 }, toward: { x: 30, y: 20 } } } },
    ]);
    // Out of the deployment area, it's blocked.
    tool.onPointerDown({ x: 150, y: 20 });
    tool.onPointerMove({ x: 160, y: 20 }, context);
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
  });
});

describe('BuildTool', () => {
  const click = (tool: BuildTool, x: number, y: number, context = PREP) => {
    tool.onPointerDown({ x, y }, context);
    return tool.onPointerUp({ x, y }, context);
  };
  const drag = (tool: BuildTool, from: { x: number; y: number }, to: { x: number; y: number }, context = PREP) => {
    tool.onPointerDown(from, context);
    tool.onPointerMove(to, context);
    return tool.onPointerUp(to, context);
  };

  const line = (from: { x: number; y: number }, to: { x: number; y: number }) => [
    { player: 0, order: { kind: 'build', structure: 0, layout: { kind: 'line', from, to } } },
  ];

  it('shows the one cell a drag starts from until it drags', () => {
    const tool = new BuildTool(0);
    tool.onPointerMove({ x: 11, y: 11 }, PREP);
    expect(tool.preview().shape).toEqual({ kind: 'footprint', area: { x: 5, y: 5, width: 1, height: 1 }, hint: 'ok' });
    tool.onPointerDown({ x: 11, y: 11 }, PREP);
    expect(tool.preview().shape).toEqual({ kind: 'footprint', area: { x: 5, y: 5, width: 1, height: 1 }, hint: 'ok' });
    tool.onKey('Escape', PREP);
    // A cell off the sandbags' end (23, 40): the cell shown is the end a drag goes on from.
    tool.onPointerMove({ x: 49, y: 79 }, PREP);
    expect(tool.preview().shape).toMatchObject({ area: { x: 23, y: 40, width: 1, height: 1 } });
  });

  it('places a fixed piece where it would stand, and a line nowhere', () => {
    const mines = new BuildTool(1);
    mines.onPointerMove({ x: 11, y: 11 }, PREP);
    // A 6 × 4 footprint round cell (5, 5): cells 3–8 across, 4–7 down.
    expect(mines.preview().placing).toEqual({ kind: 'structure', structure: 1, at: { x: 12, y: 12 } });
    const sandbags = new BuildTool(0);
    sandbags.onPointerMove({ x: 11, y: 11 }, PREP);
    expect(sandbags.preview().placing).toBeUndefined();
  });

  it('lays no line with a click: only a drag does', () => {
    const tool = new BuildTool(0);
    expect(click(tool, 11, 11)).toEqual([]);
    // A press and a release within a cell and a half is a click too.
    expect(tool.onPointerDown({ x: 11, y: 11 }, PREP)).toEqual([]);
    expect(tool.onPointerUp({ x: 13, y: 11 }, PREP)).toEqual([]);
  });

  it('places on release, not on press', () => {
    const tool = new BuildTool(0);
    expect(tool.onPointerDown({ x: 11, y: 11 }, PREP)).toEqual([]);
    expect(tool.onPointerUp({ x: 21, y: 11 }, PREP)).toHaveLength(1);
  });

  it('lays a line as long as the drag, along it, and measures it while dragging', () => {
    const tool = new BuildTool(0);
    // Cell 5 to cell 14 across: 10 cells from the start cell.
    tool.onPointerDown({ x: 11, y: 11 }, PREP);
    tool.onPointerMove({ x: 29, y: 12 }, PREP);
    expect(tool.preview().shape).toEqual({ kind: 'line', from: { x: 5, y: 5 }, to: { x: 14, y: 6 }, hint: 'ok' });
    expect(tool.line()).toEqual({ cells: 10, cost: 50 });
    expect(tool.onPointerUp({ x: 29, y: 12 }, PREP)).toEqual(line({ x: 5, y: 5 }, { x: 14, y: 6 }));
    expect(tool.line()).toBeUndefined();
  });

  it('lays a line at any angle, and in steps of 15° with Shift', () => {
    const tool = new BuildTool(0);
    // 6 across, 8 down: 11 cells long.
    expect(drag(tool, { x: 11, y: 11 }, { x: 23, y: 27 })).toEqual(line({ x: 5, y: 5 }, { x: 11, y: 13 }));
    expect(drag(tool, { x: 21, y: 11 }, { x: 11, y: 11 })).toEqual(line({ x: 10, y: 5 }, { x: 5, y: 5 }));
    // A little off the diagonal, snapped onto it.
    tool.onPointerDown({ x: 11, y: 11 }, PREP, { shift: true });
    tool.onPointerMove({ x: 31, y: 29 }, PREP, { shift: true });
    expect(tool.onPointerUp({ x: 31, y: 29 }, PREP)).toEqual(line({ x: 5, y: 5 }, { x: 14, y: 14 }));
  });

  it('goes on from the end of an own line of the same kind', () => {
    const tool = new BuildTool(0);
    // Pressed a cell off the sandbags' end (23, 40): the new line starts on it.
    expect(drag(tool, { x: 49, y: 79 }, { x: 49, y: 95 })).toEqual(line({ x: 23, y: 40 }, { x: 24, y: 47 }));
  });

  it('keeps a line within its longest and what the budget pays for', () => {
    const tool = new BuildTool(0);
    expect(drag(tool, { x: 1, y: 11 }, { x: 99, y: 11 })).toEqual(line({ x: 0, y: 5 }, { x: 29, y: 5 }));
    expect(drag(tool, { x: 1, y: 11 }, { x: 99, y: 11 }, { ...PREP, supplies: 42 })).toEqual(line({ x: 0, y: 5 }, { x: 7, y: 5 }));
  });
  it('hints blocked outside the deployment area and when the budget is short', () => {
    const tool = new BuildTool(0);
    tool.onPointerMove({ x: 101, y: 11 }, PREP);
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    // Short of the shortest line (2 cells at 5).
    tool.onPointerMove({ x: 11, y: 11 }, { ...PREP, supplies: 9 });
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    tool.onPointerMove({ x: 11, y: 11 }, { ...PREP, supplies: 10 });
    expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
  });
});

describe('engineers building in the assault', () => {
  // Engineers (unit 1) of the player's at (60, 120) m, and a site of sandbags with 1 of its
  // 4 cells built at cells (20–23, 40).
  const ENGINEERS = { ...squad(8, 60, 120), side: Side.Defender, unit: 1 };
  const SITE = { ...SANDBAGS, ref: { index: 2, version: 1 }, built: 1, progress: 0, asset: undefined };
  const ASSAULT: ToolContext = { ...CONTEXT, phase: 'assault', supplies: 0, squads: [ENGINEERS], structures: [SITE] };

  it('lays a line out for them anywhere, for free, and sends construct', () => {
    const tool = new BuildTool(0, { kind: 'engineers', squad: ENGINEERS.ref });
    expect(tool.kind).toBe('construct');
    tool.onPointerDown({ x: 151, y: 11 }, ASSAULT);
    tool.onPointerMove({ x: 169, y: 11 }, ASSAULT);
    // Outside the deployment area and with no budget: still fine, the sim judges.
    expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
    expect(tool.onPointerUp({ x: 169, y: 11 }, ASSAULT)).toEqual([
      { player: 0, order: { kind: 'construct', squad: ENGINEERS.ref, structure: 0, layout: { kind: 'line', from: { x: 75, y: 5 }, to: { x: 84, y: 5 } } } },
    ]);
  });

  it('places a field for them with a click, for free, and sends construct', () => {
    const tool = new BuildTool(1, { kind: 'engineers', squad: ENGINEERS.ref });
    tool.onPointerDown({ x: 151, y: 31 }, ASSAULT);
    expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
    const [command] = tool.onPointerUp({ x: 151, y: 31 }, ASSAULT);
    expect(command?.order).toMatchObject({ kind: 'construct', squad: ENGINEERS.ref, structure: 1, layout: { kind: 'piece', turned: false } });
  });

  it('sends selected engineers to build on at a site right-clicked', () => {
    const tool = new SelectTool();
    tool.onPointerDown({ x: 61, y: 121 }, ASSAULT);
    tool.onPointerUp({ x: 61, y: 121 }, ASSAULT);
    expect(tool.order({ x: 45, y: 81 }, ASSAULT)).toEqual([{ player: 0, order: { kind: 'work', squad: ENGINEERS.ref, site: SITE.ref } }]);
  });
});

describe('SelectTool', () => {
  const click = (tool: SelectTool, x: number, y: number, context = PREP) => {
    tool.onPointerDown({ x, y }, context);
    return tool.onPointerUp({ x, y }, context);
  };
  const drag = (tool: SelectTool, from: { x: number; y: number }, to: { x: number; y: number }, context = PREP) => {
    tool.onPointerDown(from, context);
    tool.onPointerMove(to, context);
    return tool.onPointerUp(to, context);
  };
  const order = (tool: SelectTool, x: number, y: number, context = PREP, shift = false) => tool.order({ x, y }, context, { shift });
  const selected = (tool: SelectTool) => tool.preview().selection;
  const one = (ref: { index: number; version: number }) => ({ kind: 'squads', refs: [ref] });

  it('selects own squads, structures and zones, and Delete sends the right order for each', () => {
    const tool = new SelectTool();
    // An enemy squad can't be picked.
    click(tool, 10, 10);
    expect(selected(tool)).toBeUndefined();
    click(tool, 60, 120);
    expect(selected(tool)).toEqual(one(OWN.ref));
    expect(tool.onKey('Delete')).toEqual([{ player: 0, order: { kind: 'withdraw', squad: OWN.ref } }]);
    expect(selected(tool)).toBeUndefined();
    click(tool, 41, 81);
    expect(selected(tool)).toEqual({ kind: 'structure', ref: SANDBAGS.ref });
    expect(tool.onKey('Delete')).toEqual([{ player: 0, order: { kind: 'removeStructure', structure: SANDBAGS.ref } }]);
    click(tool, 20, 61);
    expect(selected(tool)).toEqual({ kind: 'zone', ref: ZONE.ref });
    expect(tool.onKey('Backspace')).toEqual([{ player: 0, order: { kind: 'eraseZone', zone: ZONE.ref } }]);
  });

  it('never orders with the left button: a click picks what is there, empty ground deselects', () => {
    const tool = new SelectTool();
    expect(click(tool, 60, 120)).toEqual([]);
    // A click on a zone with a squad selected selects the zone.
    expect(click(tool, 20, 61)).toEqual([]);
    expect(selected(tool)).toEqual({ kind: 'zone', ref: ZONE.ref });
    click(tool, 60, 120);
    expect(click(tool, 150, 150)).toEqual([]);
    expect(selected(tool)).toBeUndefined();
  });

  it('selects every own squad inside a window, and keeps the selection when it holds none', () => {
    const tool = new SelectTool();
    const second = { ...OWN, ref: { index: 8, version: 1 }, centroid: { x: 80, y: 130 } };
    const context: ToolContext = { ...PREP, squads: [...PREP.squads, second] };
    tool.onPointerDown({ x: 50, y: 110 }, context);
    tool.onPointerMove({ x: 90, y: 140 }, context);
    expect(tool.preview().shape).toEqual({ kind: 'window', from: { x: 50, y: 110 }, to: { x: 90, y: 140 } });
    expect(tool.onPointerUp({ x: 90, y: 140 }, context)).toEqual([]);
    expect(selected(tool)).toEqual({ kind: 'squads', refs: [OWN.ref, second.ref] });
    expect(tool.preview().shape).toBeUndefined();
    // Enemy squads (at 10, 10 and 30, 10) aren't caught; an empty window deselects nothing.
    drag(tool, { x: 0, y: 0 }, { x: 40, y: 20 }, context);
    expect(selected(tool)).toEqual({ kind: 'squads', refs: [OWN.ref, second.ref] });
    // Delete sells back each.
    expect(tool.onKey('Delete')).toEqual([
      { player: 0, order: { kind: 'withdraw', squad: OWN.ref } },
      { player: 0, order: { kind: 'withdraw', squad: second.ref } },
    ]);
  });

  it('sends the selected squad to a zone or a building with a right click, or to a zone drawn with Ctrl', () => {
    const tool = new SelectTool();
    click(tool, 60, 120);
    expect(order(tool, 20, 61)).toEqual([{ player: 0, order: { kind: 'send', squad: OWN.ref, to: { kind: 'zone', zone: ZONE.ref } } }]);
    expect(order(tool, 41, 41)).toEqual([{ player: 0, order: { kind: 'send', squad: OWN.ref, to: { kind: 'building', building: 1 } } }]);
    tool.orderDown({ x: 10, y: 150 }, PREP, { shift: false, ctrl: true });
    tool.onPointerMove({ x: 30, y: 154 }, PREP);
    expect(tool.preview().shape?.kind).toBe('zone');
    expect(tool.order({ x: 30, y: 154 }, PREP, { shift: false, ctrl: true })).toEqual([
      { player: 0, order: { kind: 'send', squad: OWN.ref, to: { kind: 'newZone', area: { x: 5, y: 75, width: 11, height: 3 } } } },
    ]);
  });

  it('advances the selection to open ground, assaults on Shift, and wires a bridge with engineers', () => {
    const tool = new SelectTool();
    const ASSAULT: ToolContext = { ...PREP, phase: 'assault' };
    click(tool, 60, 120, ASSAULT);
    expect(order(tool, 150, 150, ASSAULT)).toEqual([{ player: 0, order: { kind: 'advance', squad: OWN.ref, to: { x: 150, y: 150 } } }]);
    expect(order(tool, 150, 150, ASSAULT, true)).toEqual([{ player: 0, order: { kind: 'assault', squad: OWN.ref, to: { x: 150, y: 150 } } }]);
    // A rifle squad ordered onto a bridge advances onto it.
    expect(order(tool, 21, 11, ASSAULT)[0]?.order.kind).toBe('advance');
    // Engineers wire it; a blown bridge is ground.
    const engineers = { ...OWN, unit: 1 };
    const withEngineers: ToolContext = { ...ASSAULT, squads: [...CONTEXT.squads, engineers] };
    expect(order(tool, 21, 11, withEngineers)).toEqual([{ player: 0, order: { kind: 'wire', squad: OWN.ref, bridge: 0 } }]);
    expect(order(tool, 21, 11, { ...withEngineers, destroyed: [true, false] })[0]?.order.kind).toBe('advance');
  });

  it('places the armed Assault with the next left click, then advances again', () => {
    const tool = new SelectTool();
    const ASSAULT: ToolContext = { ...PREP, phase: 'assault' };
    click(tool, 60, 120, ASSAULT);
    tool.setNext('assault');
    // On the squad itself too: an armed click is the order, not a selection.
    expect(click(tool, 61, 121, ASSAULT)).toEqual([{ player: 0, order: { kind: 'assault', squad: OWN.ref, to: { x: 61, y: 121 } } }]);
    expect(tool.nextOrder()).toBe('advance');
    expect(selected(tool)).toEqual(one(OWN.ref));
    // Disarmed: a left click on open ground deselects.
    expect(click(tool, 150, 150, ASSAULT)).toEqual([]);
    expect(selected(tool)).toBeUndefined();
  });

  it('orders a group: each squad keeps its place around the middle; a zone or building takes them all', () => {
    const tool = new SelectTool();
    const ASSAULT: ToolContext = { ...PREP, phase: 'assault' };
    const a = { ...OWN, ref: { index: 8, version: 1 }, centroid: { x: 60, y: 120 } };
    const b = { ...OWN, ref: { index: 9, version: 1 }, centroid: { x: 80, y: 130 } };
    const context: ToolContext = { ...ASSAULT, squads: [a, b] };
    drag(tool, { x: 50, y: 110 }, { x: 90, y: 140 }, context);
    // The middle is (70, 125): a 10 m to its west and 5 m north, b as far east and south.
    expect(order(tool, 150, 150, context)).toEqual([
      { player: 0, order: { kind: 'advance', squad: a.ref, to: { x: 140, y: 145 } } },
      { player: 0, order: { kind: 'advance', squad: b.ref, to: { x: 160, y: 155 } } },
    ]);
    // Kept on the map.
    expect(order(tool, 0, 0, context)[0]?.order).toMatchObject({ to: { x: 0, y: 0 } });
    expect(order(tool, 41, 41, context).map((c) => c.order)).toEqual([
      { kind: 'send', squad: a.ref, to: { kind: 'building', building: 1 } },
      { kind: 'send', squad: b.ref, to: { kind: 'building', building: 1 } },
    ]);
    // A zone drawn for them: a strip each, west to east.
    tool.orderDown({ x: 100, y: 150 }, context, { shift: false, ctrl: true });
    tool.onPointerMove({ x: 139, y: 153 }, context);
    expect(tool.order({ x: 139, y: 153 }, context, { shift: false, ctrl: true }).map((c) => c.order)).toEqual([
      { kind: 'send', squad: a.ref, to: { kind: 'newZone', area: { x: 50, y: 75, width: 10, height: 2 } } },
      { kind: 'send', squad: b.ref, to: { kind: 'newZone', area: { x: 60, y: 75, width: 10, height: 2 } } },
    ]);
    // An arrow from the middle, no zone outline.
    tool.onPointerMove({ x: 150, y: 150 }, context);
    expect(tool.preview().shape).toMatchObject({ kind: 'order', from: { x: 70, y: 125 }, to: { x: 150, y: 150 }, zone: undefined });
  });

  it('draws an arrow from the selected squad to what a right click would order', () => {
    const tool = new SelectTool();
    click(tool, 60, 120);
    tool.onPointerMove({ x: 80, y: 100 }, PREP);
    expect(tool.preview().shape).toEqual({
      kind: 'order',
      from: OWN.centroid,
      to: { x: 80, y: 100 },
      order: 'advance',
      bridge: undefined,
      zone: undefined,
      hint: 'ok',
    });
    // Outside the deployment area in prep: blocked; with Shift: an assault.
    tool.onPointerMove({ x: 150, y: 100 }, PREP, { shift: true });
    expect(tool.preview().shape).toMatchObject({ order: 'assault', hint: 'blocked' });
    tool.onKey('Escape');
    tool.onPointerMove({ x: 80, y: 100 }, PREP);
    expect(tool.preview().shape).toBeUndefined();
  });

  it('takes a zone holder’s zone along to open ground, and sends it to buildings and zones', () => {
    const tool = new SelectTool();
    const holder = { ...OWN, post: { kind: 'zone', index: ZONE.ref.index } } as const;
    const ASSAULT: ToolContext = { ...PREP, phase: 'assault', squads: [...CONTEXT.squads, holder] };
    click(tool, 60, 120, ASSAULT);
    expect(order(tool, 150, 150, ASSAULT)).toEqual([
      { player: 0, order: { kind: 'relocate', squad: OWN.ref, to: { x: 150, y: 150 }, approach: 'advance' } },
    ]);
    expect(order(tool, 150, 150, ASSAULT, true)).toEqual([
      { player: 0, order: { kind: 'relocate', squad: OWN.ref, to: { x: 150, y: 150 }, approach: 'assault' } },
    ]);
    // The armed Assault, too.
    tool.setNext('assault');
    expect(click(tool, 150, 150, ASSAULT)[0]?.order).toMatchObject({ kind: 'relocate', approach: 'assault' });
    // A building or a zone: send, as before.
    expect(order(tool, 41, 41, ASSAULT)[0]?.order).toMatchObject({ kind: 'send', to: { kind: 'building', building: 1 } });
    expect(order(tool, 20, 61, ASSAULT)[0]?.order).toMatchObject({ kind: 'send', to: { kind: 'zone', zone: ZONE.ref } });
    // A squad that holds no zone advances.
    const loose: ToolContext = { ...ASSAULT, squads: [...CONTEXT.squads, OWN] };
    expect(order(tool, 150, 150, loose)[0]?.order.kind).toBe('advance');
  });

  it('outlines where the only holder’s zone would go, red outside the deployment area in prep', () => {
    const tool = new SelectTool();
    const holder = { ...OWN, post: { kind: 'zone', index: ZONE.ref.index } } as const;
    const context: ToolContext = { ...PREP, squads: [...CONTEXT.squads, holder] };
    click(tool, 60, 120, context);
    tool.onPointerMove({ x: 61, y: 141 }, context);
    expect(tool.preview().shape).toMatchObject({ order: 'advance', zone: { x: 25, y: 69, width: 10, height: 2 }, hint: 'ok' });
    // Cell 46 is deployable, but the zone would reach cell 50.
    tool.onPointerMove({ x: 93, y: 141 }, context);
    expect(tool.preview().shape).toMatchObject({ zone: { x: 41, y: 69, width: 10, height: 2 }, hint: 'blocked' });
    // A shared zone: the arrow only.
    const shared: ToolContext = { ...context, zones: [{ ...ZONE, squads: 2 }] };
    tool.onPointerMove({ x: 61, y: 141 }, shared);
    expect(tool.preview().shape).toMatchObject({ order: 'advance', zone: undefined, hint: 'ok' });
  });

  it('selects through an own map symbol, each click the next squad, never an order', () => {
    const tool = new SelectTool();
    const second = { ...OWN, ref: { index: 8, version: 1 } };
    const box = { x: 100, y: 100, width: 10, height: 8 };
    const context: ToolContext = {
      ...PREP,
      phase: 'assault',
      squads: [...PREP.squads, second],
      symbols: [{ box, squads: [OWN.ref, second.ref] }],
    };
    expect(click(tool, 105, 104, context)).toEqual([]);
    expect(selected(tool)).toEqual(one(OWN.ref));
    expect(click(tool, 105, 104, context)).toEqual([]);
    expect(selected(tool)).toEqual(one(second.ref));
    expect(click(tool, 105, 104, context)).toEqual([]);
    expect(selected(tool)).toEqual(one(OWN.ref));
    // A right click off the symbol advances the selected squad there.
    expect(order(tool, 150, 150, context)[0]?.order.kind).toBe('advance');
  });

  it('clears a selection that disappears from the snapshot, and on Escape', () => {
    const tool = new SelectTool();
    click(tool, 20, 61);
    tool.update(PREP);
    expect(selected(tool)?.kind).toBe('zone');
    tool.update({ ...PREP, zones: [] });
    expect(selected(tool)).toBeUndefined();
    click(tool, 60, 120);
    tool.onKey('Escape');
    expect(selected(tool)).toBeUndefined();
  });

  it('drops the squads of a group that disappear, and the group once all have', () => {
    const tool = new SelectTool();
    const second = { ...OWN, ref: { index: 8, version: 1 }, centroid: { x: 80, y: 130 } };
    const context: ToolContext = { ...PREP, squads: [...PREP.squads, second] };
    drag(tool, { x: 50, y: 110 }, { x: 90, y: 140 }, context);
    tool.update({ ...PREP, squads: [second] });
    expect(selected(tool)).toEqual(one(second.ref));
    tool.update({ ...PREP, squads: [] });
    expect(selected(tool)).toBeUndefined();
  });
});

describe('selection helpers', () => {
  it('finds the squads whose centroids lie in a window, either way round', () => {
    const squads = [squad(1, 10, 10), squad(2, 30, 10), squad(3, 50, 50)];
    expect(squadsIn(squads, { x: 35, y: 20 }, { x: 5, y: 0 }).map((s) => s.ref.index)).toEqual([1, 2]);
  });

  it('cuts an area into strips across its long side', () => {
    expect(splitArea({ x: 0, y: 0, width: 10, height: 2 }, 3)).toEqual([
      { x: 0, y: 0, width: 3, height: 2 },
      { x: 3, y: 0, width: 4, height: 2 },
      { x: 7, y: 0, width: 3, height: 2 },
    ]);
    expect(splitArea({ x: 4, y: 4, width: 2, height: 6 }, 2)).toEqual([
      { x: 4, y: 4, width: 2, height: 3 },
      { x: 4, y: 7, width: 2, height: 3 },
    ]);
    // No more strips than cells.
    expect(splitArea({ x: 0, y: 0, width: 2, height: 1 }, 5)).toHaveLength(2);
  });
});

describe('TargetAbilityTool', () => {
  const ASSAULT: ToolContext = { ...CONTEXT, phase: 'assault' };

  it("follows the pointer with an area ability's circle; a click casts it there", () => {
    const tool = new TargetAbilityTool(0);
    tool.onPointerMove({ x: 40, y: 50 }, ASSAULT);
    expect(tool.preview().shape).toEqual({ kind: 'circle', center: { x: 40, y: 50 }, radius: 25, hint: 'ok' });
    expect(tool.onPointerDown({ x: 40, y: 50 }, ASSAULT)).toEqual([
      { player: 0, order: { kind: 'useAbility', ability: 0, target: { kind: 'point', at: { x: 40, y: 50 } } } },
    ]);
  });

  it("drags a line ability's corridor, its length the ability's, and casts on release", () => {
    const tool = new TargetAbilityTool(1);
    expect(tool.onPointerDown({ x: 20, y: 20 }, ASSAULT)).toEqual([]);
    tool.onPointerMove({ x: 23, y: 24 }, ASSAULT);
    expect(tool.preview().shape).toEqual({ kind: 'corridor', from: { x: 20, y: 20 }, to: { x: 80, y: 100 }, width: 10, hint: 'ok' });
    expect(tool.onPointerUp({ x: 23, y: 24 }, ASSAULT)).toEqual([
      {
        player: 0,
        order: { kind: 'useAbility', ability: 1, target: { kind: 'line', from: { x: 20, y: 20 }, toward: { x: 23, y: 24 } } },
      },
    ]);
    expect(tool.preview().shape).toBeUndefined();
  });

  it('casts nothing for a line without a heading', () => {
    const tool = new TargetAbilityTool(1);
    tool.onPointerDown({ x: 20, y: 20 }, ASSAULT);
    expect(tool.onPointerUp({ x: 20.2, y: 20 }, ASSAULT)).toEqual([]);
  });

  it('hints blocked while it cools down, and off the map', () => {
    const tool = new TargetAbilityTool(0);
    tool.onPointerMove({ x: 40, y: 50 }, { ...ASSAULT, abilities: [{ def: 0, readyInTicks: 20, availability: 'reloading', assetsReady: 0, assets: 0, ammo: undefined }] });
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    tool.onPointerMove({ x: 201, y: 50 }, ASSAULT);
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    tool.onPointerMove({ x: 199, y: 50 }, ASSAULT);
    expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
  });
  describe('from buildings (plan M15)', () => {
    // The barrage comes from guns (structure 1) that reach 100 m; the air strike flies in
    // from an air entry at (0, 100), lining up for 2 s at 50 m/s.
    const catalog: Catalog = {
      ...CATALOG,
      abilities: [
        { ...CATALOG.abilities[0]!, assets: { structures: [1], reach: { kind: 'within', range: 100 }, ammo: { kind: 'rounds', count: 5 } } },
        { ...CATALOG.abilities[1]!, warning: 2, approach: { kind: 'airEntry', speed: 50 } },
      ],
      mission: {
        ...CATALOG.mission,
        abilities: { ...CATALOG.mission.abilities, defender: { ...CATALOG.mission.abilities.defender, airEntries: [{ name: 'West air', at: { x: 0, y: 100 } }] } },
      },
    };
    const gun = (ready: number, ammo: number): StructureView => ({
      ref: { index: 9, version: 1 },
      def: 1,
      side: Side.Defender,
      area: { x: 0, y: 0, width: 3, height: 3 },
      charges: 0,
      shape: { kind: 'piece' },
      built: 9,
      progress: 0,
      asset: { readyInTicks: ready, ammo },
      uses: [{ def: 0, readyInTicks: ready, ammo }],
    });
    const withGun = (ready: number, ammo: number): ToolContext => ({ ...ASSAULT, catalog, structures: [gun(ready, ammo)] });

    it('hints blocked outside every usable gun’s reach, and shows each gun and its reach', () => {
      const tool = new TargetAbilityTool(0);
      tool.onPointerMove({ x: 50, y: 50 }, withGun(0, 5));
      expect(tool.preview().shape).toMatchObject({ hint: 'ok' });
      expect(tool.preview().aim?.assets).toEqual([{ at: { x: 3, y: 3 }, half: 3, range: 100, usable: true, readyInTicks: 0, ammo: 5 }]);
      tool.onPointerMove({ x: 150, y: 50 }, withGun(0, 5));
      expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
      // In reach, but reloading or empty.
      tool.onPointerMove({ x: 50, y: 50 }, withGun(200, 5));
      expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
      tool.onPointerMove({ x: 50, y: 50 }, withGun(0, 0));
      expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
      // No gun at all.
      tool.onPointerMove({ x: 50, y: 50 }, { ...ASSAULT, catalog });
      expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    });

    it('reads each ability from a building as it stands for that one (plan M20)', () => {
      // The gun's other ability is ready; the barrage's own record says it's reloading.
      const shared: StructureView = { ...gun(0, 5), uses: [{ def: 0, readyInTicks: 200, ammo: 5 }, { def: 1, readyInTicks: 0, ammo: undefined }] };
      const tool = new TargetAbilityTool(0);
      tool.onPointerMove({ x: 50, y: 50 }, { ...ASSAULT, catalog, structures: [shared] });
      expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
      expect(tool.preview().aim?.assets).toEqual([{ at: { x: 3, y: 3 }, half: 3, range: 100, usable: false, readyInTicks: 200, ammo: 5 }]);
    });

    it("draws a plane's way in from its air entry, turning onto the run", () => {
      const tool = new TargetAbilityTool(1);
      const context = { ...ASSAULT, catalog };
      tool.onPointerMove({ x: 150, y: 150 }, context);
      expect(tool.preview().aim?.entries).toEqual([{ x: 0, y: 100 }]);
      expect(tool.preview().aim?.path).toBeUndefined();
      tool.onPointerDown({ x: 150, y: 150 }, context);
      tool.onPointerMove({ x: 160, y: 150 }, context);
      // From the entry, round its turn, lined up 100 m before the run's start (2 s at 50 m/s).
      const path = tool.preview().aim?.path ?? [];
      expect(path[0]).toEqual({ x: 0, y: 100 });
      expect(path.slice(-3)).toEqual([{ x: 50, y: 150 }, { x: 150, y: 150 }, { x: 250, y: 150 }]);
      expect(path.length).toBeGreaterThan(4);
    });

    it('draws a circling carrier straight from its air entry to its circle (plan M21)', () => {
      const awacs: Catalog = {
        ...catalog,
        abilities: [
          catalog.abilities[0]!,
          { ...catalog.abilities[1]!, target: { kind: 'area', radius: 300 }, look: 'awacs', stationSeconds: 75, approach: { kind: 'airEntry', speed: 50 } },
        ],
      };
      const tool = new TargetAbilityTool(1);
      tool.onPointerMove({ x: 150, y: 150 }, { ...ASSAULT, catalog: awacs });
      expect(tool.preview().aim?.path).toEqual([{ x: 0, y: 100 }, { x: 150, y: 150 }]);
    });
  });
});
