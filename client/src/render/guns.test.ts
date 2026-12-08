import { describe, expect, it } from 'vitest';
import { Side, type Snapshot } from '../bridge/snapshot';
import { gunReach } from './assets';
import { GUN_BARREL_M, gunShells, MUZZLE_FLASH_MS, MUZZLE_SMOKE_MS, muzzleFlash, muzzleOf, muzzleSmoke, recoil, RECOIL_MS } from './guns';
import { shellFlightMs } from './flights';

describe("a gun's shells", () => {
  const gun = { x: 0, y: 0 };
  const strike = { side: Side.Defender, def: 0, from: { x: 300, y: 0 }, to: { x: 300, y: 0 }, firstInTicks: 0, endInTicks: 100, origin: gun };
  const snapshot = {
    strikes: [strike, { ...strike, def: 1, origin: undefined }],
    incoming: [
      { strike: 0, at: { x: 300, y: 4 }, inTicks: 10 },
      { strike: 1, at: { x: 300, y: 4 }, inTicks: 10 },
    ],
  } as unknown as Snapshot;

  it('leave their gun a flight before they land, at fast-forward too', () => {
    const shells = gunShells(snapshot, { nowMs: 0, snapshotMs: 1000, tickMs: 50 }, (def) => def === 0);
    expect(shells).toHaveLength(1);
    const [s] = shells;
    expect(s?.landMs).toBe(1500);
    expect(s?.launchMs).toBeCloseTo(1500 - shellFlightMs(gun, { x: 300, y: 4 }));
    const fast = gunShells(snapshot, { nowMs: 0, snapshotMs: 1000, tickMs: 25 }, (def) => def === 0);
    expect(fast[0]?.flightMs).toBeCloseTo((s?.flightMs ?? 0) / 2);
  });

  it('leave from the muzzle, at the end of the barrel as drawn', () => {
    expect(GUN_BARREL_M).toBe(gunReach());
    expect(muzzleOf(gun, { x: 0, y: 50 })).toEqual({ x: 0, y: GUN_BARREL_M });
  });
});

describe('a gun firing', () => {
  const shot = { at: { x: 10, y: 0 }, dir: { x: 1, y: 0 }, sinceMs: 1000 };

  it('flashes for a moment: ahead of the barrel, and out of its muzzle brake to either side', () => {
    expect(muzzleFlash(shot, 999)).toBeUndefined();
    const flash = muzzleFlash(shot, 1000);
    expect(flash?.alpha).toBe(1);
    const tips = flash?.jets.map((j) => ({ x: j[4]!, y: j[5]! })) ?? [];
    expect(tips[0]!.x).toBeGreaterThan(10);
    expect(tips[0]!.y).toBeCloseTo(0);
    expect(tips[1]!.y).toBeGreaterThan(0);
    expect(tips[2]!.y).toBeLessThan(0);
    expect(muzzleFlash(shot, 1000 + MUZZLE_FLASH_MS)).toBeUndefined();
  });

  it('blows smoke out ahead of the muzzle that drifts on and thins away', () => {
    const early = muzzleSmoke(shot, 1100);
    const late = muzzleSmoke(shot, 1000 + MUZZLE_SMOKE_MS * 0.8);
    expect(early.length).toBeGreaterThan(0);
    early.forEach((p, i) => {
      expect(p.at.x).toBeGreaterThan(10);
      expect(late[i]!.at.x).toBeGreaterThan(p.at.x);
      expect(late[i]!.alpha).toBeLessThan(p.alpha);
    });
    expect(muzzleSmoke(shot, 1000 + MUZZLE_SMOKE_MS)).toEqual([]);
  });

  it('recoils all at once and runs back out', () => {
    expect(recoil(-1)).toBe(0);
    expect(recoil(0)).toBeGreaterThan(recoil(RECOIL_MS / 2));
    expect(recoil(RECOIL_MS)).toBe(0);
  });
});
