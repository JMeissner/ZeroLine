import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { ammoPips, assetRules, reloadLeft } from './assets';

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
