import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import { arrowPolygon, attackFade, chevron, dashes, edgePointer, ellipseDashes, flow, nearestCellOf, pop, pulse } from './intel';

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

  it('flows its dashes toward the target', () => {
    // Shifted 2 along: a stub at the start, then the pattern 2 later.
    const d = dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1, 2);
    expect(d.map(([a, b]) => [a.x, b.x])).toEqual([
      [0, 1],
      [2, 5],
      [6, 9],
    ]);
    // A whole period later the pattern is back where it started.
    expect(dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1, 4)).toEqual(dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1));
    expect(flow(0, 10, 14)).toBe(0);
    expect(flow(1000, 10, 14)).toBe(10);
    expect(flow(2000, 10, 14)).toBe(6);
  });

  it("outlines the assembly area as a dashed ellipse, long across the arrow's line", () => {
    // The arrow points south (+y): the ellipse is 36 wide (x) and 24 deep (y).
    const parts = ellipseDashes({ x: 100, y: 50 }, { x: 0, y: 1 }, 18, 12, 12);
    expect(parts).toHaveLength(12);
    const points = parts.flat();
    const xs = points.map((p) => p.x);
    const ys = points.map((p) => p.y);
    expect(Math.max(...xs) - Math.min(...xs)).toBeCloseTo(36, 0);
    expect(Math.max(...ys) - Math.min(...ys)).toBeLessThanOrEqual(24.001);
    for (const p of points) expect(((p.x - 100) / 18) ** 2 + ((p.y - 50) / 12) ** 2).toBeCloseTo(1);
    // Dashes, not a closed ring: each covers 60 % of its share.
    const [first] = parts;
    const end = first?.at(-1) ?? { x: 0, y: 0 };
    const angle = Math.atan2((end.y - 50) / 12, -(end.x - 100) / 18);
    expect(angle).toBeCloseTo((0.6 / 12) * 2 * Math.PI);
  });

  it('heads a line with a small chevron at its tip', () => {
    const [lx, ly, tx, ty, rx, ry, nx, ny] = chevron({ x: 10, y: 0 }, { x: 1, y: 0 }, 10);
    expect([tx, ty]).toEqual([10, 0]);
    expect([lx, rx]).toEqual([0, 0]);
    expect([ly, ry]).toEqual([5, -5]);
    expect([nx, ny]).toEqual([4.5, 0]);
  });

  it('pops a new report from 1.2 down to 1', () => {
    expect(pop(0, 600, 1.2)).toBe(1.2);
    expect(pop(300, 600, 1.2)).toBeCloseTo(1.05);
    expect(pop(600, 600, 1.2)).toBe(1);
    expect(pop(5000, 600, 1.2)).toBe(1);
  });

  it('points at a staging point off screen from the edge of the view', () => {
    const view = { x: 0, y: 0, width: 100, height: 60 };
    expect(edgePointer({ x: 50, y: 30 }, view, 5)).toBeUndefined();
    expect(edgePointer({ x: 200, y: 30 }, view, 5)).toEqual({ at: { x: 95, y: 30 }, along: { x: 1, y: 0 } });
    const corner = edgePointer({ x: -50, y: -50 }, view, 5);
    expect(corner?.at).toEqual({ x: 5, y: 5 });
    expect(corner?.along.x).toBeCloseTo(-Math.SQRT1_2);
    expect(corner?.along.y).toBeCloseTo(-Math.SQRT1_2);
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
