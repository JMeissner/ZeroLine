import { describe, expect, it } from 'vitest';
import { Side } from '../bridge/snapshot';
import {
  ARC_SHADOW,
  FLIGHT_MARGIN_M,
  groundSeen,
  SHELL_MAX_MS,
  SHELL_MS,
  SHELL_SPEED,
  LIGHT,
  arcApex,
  shellArc,
  shellFall,
  shellFlightMs,
  shellFraction,
  shellStart,
} from './flights';

const BOUNDS = { width: 400, height: 300 };

describe('shells', () => {
  it('slide along their track over the last SHELL_MS, landing on the point', () => {
    expect(shellFraction(SHELL_MS + 1)).toBeUndefined();
    expect(shellFraction(SHELL_MS)).toBe(0);
    expect(shellFraction(SHELL_MS / 4)).toBeCloseTo(0.75);
    expect(shellFraction(0)).toBe(1);
    expect(shellFraction(-1)).toBeUndefined();
    expect(shellFraction(1000, 2000)).toBeCloseTo(0.5);
  });

  it('come down from high above their shadow onto the point', () => {
    const impact = { x: 100, y: 100 };
    const high = shellFall({ x: 90, y: 100 }, impact, 50, 0);
    expect(high.shadow).toEqual({ x: 90, y: 100 });
    expect(high.lift).toBe(50);
    // Drawn toward the light from its shadow: up and to the left.
    expect(high.body.x).toBeCloseTo(90 - LIGHT.x * 50);
    expect(high.body.y).toBeCloseTo(100 - LIGHT.y * 50);
    expect(high.body.y).toBeLessThan(70);
    const half = shellFall({ x: 90, y: 100 }, impact, 50, 0.5);
    expect(half.shadow).toEqual({ x: 95, y: 100 });
    expect(half.lift).toBe(25);
    const landed = shellFall({ x: 90, y: 100 }, impact, 50, 1);
    expect(landed).toEqual({ shadow: impact, body: impact, lift: 0 });
  });

  it("fly in from past the player's left edge and the enemy's right edge", () => {
    const impact = { x: 100, y: 100 };
    const ours = shellStart(impact, Side.Defender, BOUNDS, 50);
    expect(ours).toEqual({ x: -FLIGHT_MARGIN_M, y: 100 });
    expect(shellFall(ours, impact, 50, 0).body.x).toBeLessThan(-FLIGHT_MARGIN_M);
    const theirs = shellStart(impact, Side.Attacker, BOUNDS, 50);
    expect(theirs.y).toBe(100);
    // The shell, drawn up-left of its shadow, starts past the right edge too.
    expect(shellFall(theirs, impact, 50, 0).body.x).toBeCloseTo(BOUNDS.width + FLIGHT_MARGIN_M);
    expect(shellFlightMs(ours, impact)).toBeCloseTo(((100 + FLIGHT_MARGIN_M) / SHELL_SPEED) * 1000);
    expect(shellFlightMs({ x: -5000, y: 100 }, impact)).toBe(SHELL_MAX_MS);
  });
});

describe('a shell from its gun', () => {
  const gun = { x: 20, y: 200 };
  const impact = { x: 320, y: 100 };

  it('flies straight from the gun onto the impact, its shadow showing how high it is', () => {
    const apex = arcApex(gun, impact, 1000);
    expect(apex).toBeCloseTo(0.3 * Math.hypot(300, 100));
    expect(shellArc(gun, impact, apex, 0)).toEqual({ shadow: gun, body: gun, lift: 0 });
    // Seen from above, always on the line from the gun to the impact: it never curves.
    for (const f of [0.1, 0.3, 0.5, 0.8]) {
      const { body } = shellArc(gun, impact, apex, f);
      const cross = (body.x - gun.x) * (impact.y - gun.y) - (body.y - gun.y) * (impact.x - gun.x);
      expect(cross).toBeCloseTo(0);
    }
    const top = shellArc(gun, impact, apex, 0.5);
    expect(top.lift).toBeCloseTo(apex);
    expect(top.body).toEqual({ x: 170, y: 150 });
    // Its shadow falls away from the light, farther the higher it is.
    expect(top.shadow.x - top.body.x).toBeCloseTo(LIGHT.x * apex * ARC_SHADOW);
    expect(top.shadow.y - top.body.y).toBeCloseTo(LIGHT.y * apex * ARC_SHADOW);
    expect(shellArc(gun, impact, apex, 1)).toEqual({ shadow: impact, body: impact, lift: 0 });
    // Lands when the snapshot says: the fraction reaches 1 at its impact's time.
    expect(shellFraction(0, shellFlightMs(gun, impact))).toBe(1);
  });

  it('rises no higher than its cap', () => {
    expect(arcApex(gun, impact, 40)).toBe(40);
  });
});

describe("an enemy shell in the fog", () => {
  // A 4 × 2 sight grid of 10 m cells: the viewer sees only cell (1, 0).
  const grid = { width: 4, height: 2, cellSize: 10 };
  const fog = new Uint32Array([1 << 1]);

  it('shows only over ground the viewer sees', () => {
    expect(groundSeen(fog, Side.Defender, grid, { x: 15, y: 5 })).toBe(true);
    expect(groundSeen(fog, Side.Defender, grid, { x: 5, y: 5 })).toBe(false);
    expect(groundSeen(fog, Side.Defender, grid, { x: 15, y: 15 })).toBe(false);
    expect(groundSeen(fog, Side.Defender, grid, { x: -1, y: 5 })).toBe(false);
    expect(groundSeen(new Uint32Array(0), 'all', grid, { x: 5, y: 5 })).toBe(true);
  });
});
