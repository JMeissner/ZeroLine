import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { ammoPips, assetRules, buildingOf, reloadLeft, restingFacing, sandbagArcs, slew } from './assets';

describe('an ability’s building', () => {
  it('reloads as its ability’s cooldown and holds its rounds', () => {
    const catalog = {
      abilities: [
        { cooldown: 45, assets: { structures: [5], reach: { kind: 'within', range: 500 }, ammo: { kind: 'rounds', count: 5 } } },
        { cooldown: 30, assets: { structures: [6], reach: { kind: 'anywhere' }, ammo: { kind: 'unlimited' } } },
        { cooldown: 10 },
      ],
    } as unknown as Catalog;
    const rules = assetRules(catalog);
    expect(rules.get(5)).toEqual({ reloadTicks: 900, rounds: 5 });
    expect(rules.get(6)).toEqual({ reloadTicks: 600, rounds: undefined });
    expect(rules.size).toBe(2);
  });

  it('empties its ring as it reloads and shows a pip per round left', () => {
    expect(reloadLeft(0, 900)).toBe(0);
    expect(reloadLeft(450, 900)).toBe(0.5);
    expect(reloadLeft(2000, 900)).toBe(1);
    expect(ammoPips(3, 5)).toEqual([true, true, true, false, false]);
    expect(ammoPips(undefined, undefined)).toEqual([]);
  });
});

describe('an ability’s building as drawn', () => {
  it('is a gun, a drone station or an air control post by its id', () => {
    expect(buildingOf('artillery_gun')).toBe('gun');
    expect(buildingOf('drone_station')).toBe('station');
    expect(buildingOf('air_control_post')).toBe('post');
    expect(buildingOf('air_search_radar')).toBe('radar');
    expect(buildingOf('helipad')).toBe('helipad');
    expect(buildingOf('sandbags')).toBeUndefined();
  });

  it('faces the middle of the map before it fires', () => {
    const bounds = { width: 400, height: 200 };
    expect(restingFacing({ x: 0, y: 100 }, bounds)).toBeCloseTo(0);
    expect(restingFacing({ x: 400, y: 100 }, bounds)).toBeCloseTo(Math.PI);
    expect(restingFacing({ x: 200, y: 100 }, bounds)).toBe(0);
  });

  it('turns its gun the short way, at most a step at a time', () => {
    expect(slew(0, 1, 0.25)).toBeCloseTo(0.25);
    expect(slew(0, 0.1, 0.25)).toBeCloseTo(0.1);
    // From just short of a half turn one way to just past it: the short way round.
    expect(slew(3, -3, 0.1)).toBeCloseTo(3.1);
  });

  it('rings itself with sandbags, open at the back', () => {
    const arcs = sandbagArcs(0, 0.9, 10);
    expect(arcs).toHaveLength(10);
    const ends = arcs.flat();
    // Nothing behind it (at π), within the gap.
    for (const a of ends) expect(Math.abs(Math.atan2(Math.sin(a - Math.PI), Math.cos(a - Math.PI)))).toBeGreaterThanOrEqual(0.45 - 1e-9);
  });
});
