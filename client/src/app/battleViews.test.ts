import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { assetsText } from '../ui/hud/AbilityBar';
import { blockedText } from './battleViews';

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
