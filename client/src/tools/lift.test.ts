import { beforeEach, describe, expect, it } from 'vitest';
import type { Catalog, CatalogAbility } from '../bridge/protocol';
import { Side, type SquadView, type StructureView } from '../bridge/snapshot';
import { squadToLift } from './lift';
import { TargetAbilityTool } from './TargetAbilityTool';
import type { ToolContext } from './Tool';

const squad = (index: number, unit: number, x: number, y: number, side: Side = Side.Defender) =>
  ({ ref: { index, version: 1 }, side, unit, centroid: { x, y } }) as SquadView;

const unit = (id: string, radius: number, mobility = 'mobile') => ({ id, radius, mobility: { kind: mobility }, weapon: 0 });

/** A lift (30 m) from the helipad (structure 0), flown by a helicopter. */
const LIFT = {
  id: 'airlift',
  cost: 0,
  target: { kind: 'lift', radius: 30 },
  warning: 4,
  approach: { kind: 'takeoff', speed: 60 },
  assets: { structures: [0], reach: { kind: 'anywhere' }, ammo: { kind: 'unlimited' } },
  carrier: { aircraft: 0, count: 1 },
} as unknown as CatalogAbility;

const CATALOG = {
  units: [unit('rifle_squad', 0.4), unit('humvee', 1.2), unit('mortar', 0.4, 'emplaced')],
  weapons: [{ id: 'rifle' }],
  structures: [{ id: 'helipad' }],
  aircraft: [{ id: 'transport_helicopter', altitude: 120, airframe: 'helicopter' }],
  abilities: [LIFT],
  mission: { abilities: { defender: { airEntries: [] }, attacker: { airEntries: [] } } },
} as unknown as Catalog;

const PAD = { def: 0, side: Side.Defender, area: { x: 0, y: 0, width: 5, height: 5 }, built: 25, uses: [{ def: 0, readyInTicks: 0, ammo: undefined }] } as unknown as StructureView;

const RIFLES = squad(1, 0, 60, 60);
const CONTEXT = {
  squads: [RIFLES, squad(2, 1, 100, 60), squad(3, 0, 60, 100, Side.Attacker), squad(4, 2, 100, 100)],
  structures: [PAD],
  cellSize: 2,
  mapWidth: 100,
  mapHeight: 100,
  catalog: CATALOG,
  player: Side.Defender,
  phase: 'assault',
  command: { points: 0, max: 0, progress: 0 },
  abilities: [{ def: 0, readyInTicks: 0 }],
  symbols: [],
} as unknown as ToolContext;

describe('the squad an airlift picks', () => {
  it('is the nearest own one on foot: no vehicle, no gun, no enemy', () => {
    expect(squadToLift({ x: 63, y: 62 }, CONTEXT)).toBe(RIFLES);
    expect(squadToLift({ x: 100, y: 60 }, CONTEXT)).toBeUndefined();
    expect(squadToLift({ x: 60, y: 100 }, CONTEXT)).toBeUndefined();
    expect(squadToLift({ x: 100, y: 100 }, CONTEXT)).toBeUndefined();
  });

  it('is the first one that can ride on the map symbol under the click', () => {
    const box = { x: 140, y: 140, width: 20, height: 20 };
    const symbols = [{ box, squads: [{ index: 2, version: 1 }, RIFLES.ref] }];
    expect(squadToLift({ x: 150, y: 150 }, { ...CONTEXT, symbols })).toBe(RIFLES);
  });
});

describe('TargetAbilityTool with a lift', () => {
  let tool: TargetAbilityTool;
  beforeEach(() => {
    tool = new TargetAbilityTool(0);
  });
  const cast = { player: 0, order: { kind: 'useAbility', ability: 0, target: { kind: 'lift', squad: RIFLES.ref, to: { x: 150, y: 80 } } } };

  it('picks a squad, then the spot, showing the way from the pad to both', () => {
    expect(tool.step(CONTEXT)).toBe('squad');
    tool.onPointerMove({ x: 62, y: 60 }, CONTEXT);
    expect(tool.preview().shape).toMatchObject({ kind: 'circle', center: RIFLES.centroid, hint: 'ok' });
    expect(tool.onPointerDown({ x: 62, y: 60 }, CONTEXT)).toEqual([]);
    expect(tool.step(CONTEXT)).toBe('spot');
    expect(tool.preview().selection).toEqual({ kind: 'squads', refs: [RIFLES.ref] });
    tool.onPointerMove({ x: 150, y: 80 }, CONTEXT);
    expect(tool.preview().shape).toMatchObject({ kind: 'circle', center: { x: 150, y: 80 }, hint: 'ok' });
    expect(tool.preview().aim?.path).toEqual([{ x: 5, y: 5 }, RIFLES.centroid, { x: 150, y: 80 }]);
    expect(tool.onPointerDown({ x: 150, y: 80 }, CONTEXT)).toEqual([cast]);
  });

  it('picks nothing where no squad can ride', () => {
    expect(tool.onPointerDown({ x: 100, y: 60 }, CONTEXT)).toEqual([]);
    expect(tool.step(CONTEXT)).toBe('squad');
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
  });

  it('starts at the spot with a squad already selected, and goes back to picking one', () => {
    tool = new TargetAbilityTool(0, RIFLES.ref);
    expect(tool.onPointerDown({ x: 150, y: 80 }, CONTEXT)).toEqual([cast]);
    expect(tool.back(CONTEXT)).toBe(true);
    expect(tool.step(CONTEXT)).toBe('squad');
    expect(tool.back(CONTEXT)).toBe(false);
  });

  it('asks for a squad again when the picked one is gone or cannot ride', () => {
    tool = new TargetAbilityTool(0, RIFLES.ref);
    expect(tool.step({ ...CONTEXT, squads: [] })).toBe('squad');
    expect(new TargetAbilityTool(0, { index: 2, version: 1 }).step(CONTEXT)).toBe('squad');
  });

  it('marks a spot off the map or a reloading pad as blocked', () => {
    tool = new TargetAbilityTool(0, RIFLES.ref);
    tool.onPointerMove({ x: 300, y: 80 }, CONTEXT);
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
    const uses = [{ def: 0, readyInTicks: 90, ammo: undefined }];
    tool.onPointerMove({ x: 150, y: 80 }, { ...CONTEXT, structures: [{ ...PAD, uses } as StructureView] });
    expect(tool.preview().shape).toMatchObject({ hint: 'blocked' });
  });
});
