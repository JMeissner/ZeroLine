import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { type TestStructure, testSnapshot } from '../bridge/testSnapshots';
import { assetsText } from '../ui/hud/AbilityBar';
import { blockedText, MissionTracker } from './battleViews';

/** The barrage comes from guns (structure 1), the drone from stations (2); the mission sells
 * guns but no stations. */
const catalog = {
  structures: [{ name: 'Sandbag position' }, { name: 'Artillery gun' }, { name: 'Drone station' }],
  abilities: [{ assets: { structures: [1] } }, { assets: { structures: [2] } }, {}],
  mission: { structures: [0, 1] },
} as unknown as Catalog;

describe('an ability that can’t be cast', () => {
  it('says why as the sim does: a building to build, none left, or every gun empty', () => {
    expect(blockedText({ def: 0, availability: 'noAsset' }, catalog)).toBe('Build an Artillery gun first');
    expect(blockedText({ def: 1, availability: 'noAsset' }, catalog)).toBe('No Drone station left');
    expect(blockedText({ def: 0, availability: 'empty' }, catalog)).toBe('Your Artillery guns are out of ammo');
    expect(blockedText({ def: 0, availability: 'reloading' }, catalog)).toBeUndefined();
    expect(blockedText({ def: 2, availability: 'ready' }, catalog)).toBeUndefined();
  });

  it('shows its buildings ready of standing, and the ammo left', () => {
    const item = { index: 0, id: 'artillery_barrage', name: 'Artillery barrage', cost: 0, readySeconds: 0, cooldown: 45, blocked: undefined };
    expect(assetsText({ ...item, assets: { ready: 1, standing: 2, ammo: 7 } })).toBe('1/2 · 7');
    expect(assetsText({ ...item, assets: { ready: 0, standing: 1, ammo: undefined } })).toBe('0/1');
    expect(assetsText({ ...item, assets: { ready: 0, standing: 0, ammo: 0 } })).toBeUndefined();
    expect(assetsText({ ...item, assets: undefined })).toBeUndefined();
  });
});

describe('a structure the mission limits', () => {
  it('shows how many the player has of the most, and only the player’s count', () => {
    const fixed = { kind: 'fixed', width: 3, height: 3 };
    const limited = {
      structures: [
        { id: 'sandbags', name: 'Sandbag position', cost: 5, shape: { kind: 'line', length: { min: 2, default: 4, max: 30 } }, effect: { kind: 'ground', hp: 100 }, on: ['open'], role: '' },
        { id: 'artillery_gun', name: 'Artillery gun', cost: 120, shape: fixed, effect: { kind: 'ground', hp: 300 }, on: ['open'], role: '' },
      ],
      units: [],
      weapons: [],
      movementClasses: [],
      mission: { budget: 1000, units: [], structures: [0, 1], limits: [[1, 2]], abilities: { defender: {}, attacker: {} } },
    } as unknown as Catalog;
    const gun = (index: number, side: Side): TestStructure => ({ ref: { index, version: 1 }, def: 1, side, area: { x: index * 4, y: 0, width: 3, height: 3 }, charges: 0, shape: { kind: 'piece' }, built: 9, progress: 0 });
    const tracker = new MissionTracker();
    tracker.setCatalog(limited, 2);
    const view = (structures: TestStructure[]) => tracker.add(testSnapshot(1, { viewer: Side.Defender, phase: 'prep', structures }), []);
    expect(view([])?.structures.map((s) => s.limit)).toEqual([undefined, { most: 2, have: 0 }]);
    expect(view([gun(1, Side.Defender), gun(2, Side.Attacker)])?.structures[1]?.limit).toEqual({ most: 2, have: 1 });
    // Nothing else changed, but the count did: a new view.
    expect(view([gun(1, Side.Defender), gun(3, Side.Defender)])?.structures[1]?.limit).toEqual({ most: 2, have: 2 });
    expect(view([gun(1, Side.Defender), gun(3, Side.Defender)])).toBeUndefined();
  });
});
