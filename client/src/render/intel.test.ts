import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import { arrowPolygon, attackFade, conveyor, dashes, edgePointer, nearestCellOf, pop, pulse, ringArcs, vee, veeCrossings } from './intel';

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

  it('cuts a line into dashes, shifted along it', () => {
    const d = dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1);
    expect(d.map(([a, b]) => [a.x, b.x])).toEqual([
      [0, 3],
      [4, 7],
      [8, 10],
    ]);
    expect(dashes({ x: 0, y: 0 }, { x: 0, y: 0 }, 3, 1)).toEqual([]);
    // Shifted 2 along: a stub at the start, then the pattern 2 later.
    const shifted = dashes({ x: 0, y: 0 }, { x: 10, y: 0 }, 3, 1, 2);
    expect(shifted.map(([a, b]) => [a.x, b.x])).toEqual([
      [0, 1],
      [2, 5],
      [6, 9],
    ]);
  });

  it('heads a line with an open chevron at its tip', () => {
    const [lx, ly, tx, ty, rx, ry] = vee({ x: 10, y: 0 }, { x: 1, y: 0 }, 8);
    expect([tx, ty]).toEqual([10, 0]);
    expect([lx, rx]).toEqual([7, 7]);
    expect([ly, ry]).toEqual([4, -4]);
  });

  describe('the massing mark', () => {
    const belt = { period: 2000, count: 2, from: 1.45, to: 0.2, shrink: 0.35, fadeIn: 0.15, fadeOut: 0.35 };

    it('runs its chevrons inward, shrinking, and starts the next outside', () => {
      const [first, second] = conveyor(0, belt);
      expect(first).toEqual({ distance: 1.45, scale: 1, alpha: 0 });
      expect(second?.distance).toBeCloseTo(0.825);
      expect(second?.scale).toBeCloseTo(0.675);
      expect(second?.alpha).toBe(1);
      // Later, each is nearer the center and smaller.
      const [later] = conveyor(500, belt);
      expect(later?.distance).toBeLessThan(1.45);
      expect(later?.scale).toBeLessThan(1);
      expect(later?.alpha).toBe(1);
      // It fades out as it reaches the center; after a whole period, the loop repeats.
      expect(conveyor(1990, belt)[0]?.alpha).toBeLessThan(0.05);
      const again = conveyor(2000, belt);
      expect(again[0]?.distance).toBeCloseTo(1.45);
      expect(again[1]?.distance).toBeCloseTo(0.825);
    });

    it('keeps the whole ring with nothing crossing it', () => {
      expect(ringArcs({ x: 0, y: 0 }, 15, 3, [])).toEqual([[0, 2 * Math.PI]]);
      const far = { a: { x: 100, y: 0 }, b: { x: 100, y: 10 }, clear: 2 };
      expect(ringArcs({ x: 0, y: 0 }, 15, 3, [far])).toEqual([[0, 2 * Math.PI]]);
    });

    it('leaves a gap in its ring where a chevron crosses it', () => {
      // A line across the ring's east side: one arc round the rest, not split at angle 0.
      const crossing = { a: { x: 10, y: 0 }, b: { x: 20, y: 0 }, clear: 2.5 };
      const arcs = ringArcs({ x: 0, y: 0 }, 15, 3, [crossing]);
      expect(arcs).toHaveLength(1);
      const [[start, end] = [0, 0]] = arcs;
      // The gap is as wide as the clearance at the ring's inside edge (2.5 m at 13.5 m).
      const gap = 2 * Math.PI - (end - start);
      expect(gap).toBeGreaterThan(2 * Math.asin(2.5 / 13.5));
      expect(gap).toBeLessThan(2 * Math.asin(2.5 / 13.5) + 0.04);
      expect(start).toBeCloseTo(-end + 2 * Math.PI, 1);
    });

    it('drops a piece of ring too short to read', () => {
      // Two crossings 2 m apart at the ring's east side: what's between them is left out.
      const at = (y: number) => ({ a: { x: 10, y }, b: { x: 20, y }, clear: 0.5 });
      const arcs = ringArcs({ x: 0, y: 0 }, 15, 3, [at(-1), at(1)]);
      expect(arcs).toHaveLength(1);
    });

    it("keeps the ring clear of a chevron's arms and of its sharp tip", () => {
      const [left, right, tip] = veeCrossings({ x: 10, y: 0 }, { x: 1, y: 0 }, 8, 2, 1.5);
      expect(left?.clear).toBe(2.5);
      expect(right?.clear).toBe(2.5);
      // The miter reaches past the tip.
      expect(tip?.b.x).toBeGreaterThan(10);
      expect(tip?.clear).toBe(1.5);
    });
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

  it('fades out after the attack went in, and pulses', () => {
    expect(attackFade(0, 200)).toBe(1);
    expect(attackFade(100, 200)).toBe(1);
    expect(attackFade(167, 200)).toBeCloseTo(0.495, 2);
    expect(attackFade(200, 200)).toBe(0);
    expect(pulse(0, 3000, 0.4)).toBeCloseTo(1);
    expect(pulse(1500, 3000, 0.4)).toBeCloseTo(0.4);
  });
});
