import { describe, expect, it } from 'vitest';
import type { Catalog, CatalogUnit, CatalogWeapon } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { type TestStructure, type TestWorld, testSnapshot } from '../bridge/testSnapshots';
import { structureReach, unitReach } from '../content/reach';
import { coverage } from './coverage';
import { type Marks, NO_MARKS } from './Layer';

const weapon = (id: string, range: number, trajectory: CatalogWeapon['trajectory'] = { kind: 'direct' }) => ({ id, range, trajectory }) as CatalogWeapon;
const unit = (id: string, sight: number, weapon: number, mobility: CatalogUnit['mobility'] = { kind: 'mobile' }) => ({ id, sight, weapon, mobility }) as CatalogUnit;

/** A rifle squad, a mortar team, an AT gun; an artillery gun (reaches 500 m), a drone
 * station (anywhere) and an observation post (sees 350 m). */
const CATALOG = {
  units: [unit('rifle_squad', 140, 0), unit('mortar_team', 120, 1), unit('at_gun', 160, 2, { kind: 'emplaced', arc: 60, shield: 0.6 })],
  weapons: [weapon('rifle', 120), weapon('mortar', 300, { kind: 'arc', minRange: 40, flight: 4 }), weapon('at_gun', 250)],
  abilities: [
    { id: 'artillery_barrage', assets: { structures: [0], reach: { kind: 'within', range: 500 } } },
    { id: 'recon_drone', assets: { structures: [1], reach: { kind: 'anywhere' } } },
    { id: 'air_strike' },
  ],
  structures: [{ id: 'artillery_gun' }, { id: 'drone_station' }, { id: 'observation_post', sight: 350 }],
} as unknown as Catalog;

const squad = (index: number, side: Side, unit: number, x: number, y: number) => ({
  ref: { index, version: 1 },
  side,
  unit,
  status: 'holding' as const,
  centroid: [x, y] as [number, number],
});

const building = (index: number, def: number, side: Side): TestStructure => ({
  ref: { index, version: 1 },
  def,
  side,
  area: { x: 10, y: 20, width: 2, height: 2 },
  charges: 0,
  shape: { kind: 'piece' },
  built: 4,
  progress: 0,
});

/** The defender's view: a rifle squad, an AT gun facing +y, an enemy squad; an artillery
 * gun and a drone station. */
const WORLD: TestWorld = {
  viewer: Side.Defender,
  phase: 'prep',
  squads: [squad(1, Side.Defender, 0, 10, 10), squad(2, Side.Defender, 2, 50, 50), squad(3, Side.Attacker, 0, 90, 90)],
  agents: [
    { prev: [10, 10], pos: [10, 10], side: Side.Defender, squadSlot: 1, heading: 0 },
    { prev: [50, 50], pos: [50, 50], side: Side.Defender, squadSlot: 2, heading: Math.PI / 2 },
  ],
  structures: [building(1, 0, Side.Defender), building(2, 1, Side.Defender)],
};

const marks = (more: Partial<Marks>): Marks => ({ ...NO_MARKS, ...more });

describe('how far a unit or building reaches', () => {
  it('reads sight, range, a lobbed weapon’s least range and an emplaced gun’s arc', () => {
    expect(unitReach(CATALOG, 0)).toEqual({ sight: 140, range: 120, minRange: 0, arc: undefined });
    expect(unitReach(CATALOG, 1)).toEqual({ sight: 120, range: 300, minRange: 40, arc: undefined });
    expect(unitReach(CATALOG, 2)).toEqual({ sight: 160, range: 250, minRange: 0, arc: 60 });
    expect(unitReach(CATALOG, 9)).toBeUndefined();
  });

  it('gives a building the reach of the abilities cast from it, none when they reach anywhere', () => {
    expect(structureReach(CATALOG, 0)).toBe(500);
    expect(structureReach(CATALOG, 1)).toBeUndefined();
    expect(structureReach(CATALOG, 5)).toBeUndefined();
  });
});

describe('the reach layer’s rings', () => {
  it('rings every own squad and artillery gun in prep, faintly, an emplaced gun as its wedge', () => {
    const list = coverage(testSnapshot(1, WORLD), NO_MARKS, CATALOG, 2);
    expect(list).toHaveLength(3);
    expect(list[0]).toEqual({ kind: 'squad', center: { x: 10, y: 10 }, sight: 140, fire: { kind: 'round', range: 120 }, minRange: 0, emphasis: 'faint' });
    const gun = list[1];
    expect(gun?.kind === 'squad' && gun.fire.kind === 'wedge' && gun.fire).toMatchObject({ arc: 60, range: 250 });
    if (gun?.kind === 'squad' && gun.fire.kind === 'wedge') {
      // Facing +y: a meter ahead is a meter further down.
      expect(gun.fire.toward.x).toBeCloseTo(50);
      expect(gun.fire.toward.y).toBeCloseTo(51);
    }
    expect(list[2]).toEqual({ kind: 'building', center: { x: 22, y: 42 }, reach: 500, emphasis: 'faint' });
  });

  it('draws the selected one firm, and after prep only it', () => {
    const selected = marks({ squads: [{ index: 1, version: 1 }] });
    expect(coverage(testSnapshot(1, WORLD), selected, CATALOG, 2)[0]?.emphasis).toBe('firm');
    const assault = testSnapshot(1, { ...WORLD, phase: 'assault' });
    expect(coverage(assault, NO_MARKS, CATALOG, 2)).toEqual([]);
    expect(coverage(assault, selected, CATALOG, 2).map((c) => c.center)).toEqual([{ x: 10, y: 10 }]);
    const gun = coverage(assault, marks({ structure: { index: 1, version: 1 } }), CATALOG, 2);
    expect(gun).toEqual([{ kind: 'building', center: { x: 22, y: 42 }, reach: 500, emphasis: 'firm' }]);
  });

  it('leaves the buildings to an ability tool’s aim while one is picked', () => {
    const aiming = marks({ aim: { assets: [], path: undefined, entries: [], threats: [], exposed: [] } });
    expect(coverage(testSnapshot(1, WORLD), aiming, CATALOG, 2).every((c) => c.kind === 'squad')).toBe(true);
  });

  it('rings what’s being placed where it would stand, an AT gun all round until it faces a way', () => {
    const at = { x: 5, y: 5 };
    const placing = (p: Marks['placing']) => coverage(undefined, marks({ placing: p }), CATALOG, 2);
    expect(placing({ kind: 'unit', unit: 1, at, toward: undefined })).toEqual([
      { kind: 'squad', center: at, sight: 120, fire: { kind: 'round', range: 300 }, minRange: 40, emphasis: 'firm' },
    ]);
    expect(placing({ kind: 'unit', unit: 2, at, toward: undefined })[0]).toMatchObject({ fire: { kind: 'round', range: 250 } });
    expect(placing({ kind: 'unit', unit: 2, at, toward: { x: 9, y: 5 } })[0]).toMatchObject({ fire: { kind: 'wedge', toward: { x: 9, y: 5 }, arc: 60 } });
    expect(placing({ kind: 'structure', structure: 0, at })).toEqual([{ kind: 'building', center: at, reach: 500, emphasis: 'firm' }]);
    expect(placing({ kind: 'structure', structure: 1, at })).toEqual([]);
    expect(placing({ kind: 'structure', structure: 2, at })).toEqual([{ kind: 'tower', center: at, sight: 350, emphasis: 'firm' }]);
  });

  it('rings how far an observation post sees, in prep', () => {
    const world = { ...WORLD, structures: [building(4, 2, Side.Defender)] };
    const rings = coverage(testSnapshot(1, world), NO_MARKS, CATALOG, 2).filter((c) => c.kind === 'tower');
    expect(rings).toEqual([{ kind: 'tower', center: { x: 22, y: 42 }, sight: 350, emphasis: 'faint' }]);
  });
});
