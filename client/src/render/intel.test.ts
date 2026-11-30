import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import { arrowPolygon, attackFade, dashes, nearestCellOf, pulse } from './intel';

describe('the intel arrow', () => {
  // 4 × 2 cells of 2 m: sector 0 on the west half, 1 on the east.
  const grid: Grid<number> = { width: 4, height: 2, cells: [0, 0, 1, 1, 0, 0, 1, 1] };

  it('ends at the target sector cell nearest the staging point', () => {
    expect(nearestCellOf(grid, 0, { x: 7, y: 3.5 }, 2)).toEqual({ x: 3, y: 3 });
    expect(nearestCellOf(grid, 1, { x: 0, y: 0 }, 2)).toEqual({ x: 5, y: 1 });
    expect(nearestCellOf(grid, 2, { x: 0, y: 0 }, 2)).toBeUndefined();
  });

  it('is a shaft and a head, pointing at its tip', () => {
    const p = arrowPolygon({ x: 0, y: 0 }, { x: 10, y: 0 }, 2, 4);
    expect(p).toEqual([0, 1, 6, 1, 6, 2, 10, 0, 6, -2, 6, -1, 0, -1].map((v) => v + 0));
    // A head longer than the arrow is the whole arrow.
    const short = arrowPolygon({ x: 0, y: 0 }, { x: 0, y: 3 }, 2, 4);
    expect(short.slice(6, 8)).toEqual([0, 3]);
    expect(short[2]).toBeCloseTo(-1);
    expect(short[3]).toBeCloseTo(0);
  });

  it('is dashed while the enemy gathers', () => {
    const d = dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1);
    expect(d.map(([a, b]) => [a.x, b.x])).toEqual([
      [0, 3],
      [4, 7],
      [8, 10],
    ]);
    expect(dashes({ x: 0, y: 0 }, { x: 0, y: 0 }, 3, 1)).toEqual([]);
  });

  it("fades out after the attack went in, and a gathering's arrow pulses", () => {
    expect(attackFade(0, 200)).toBe(1);
    expect(attackFade(100, 200)).toBe(1);
    expect(attackFade(167, 200)).toBeCloseTo(0.495, 2);
    expect(attackFade(200, 200)).toBe(0);
    expect(pulse(0, 3000, 0.4)).toBeCloseTo(1);
    expect(pulse(1500, 3000, 0.4)).toBeCloseTo(0.4);
  });
});
