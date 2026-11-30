import { describe, expect, it } from 'vitest';
import { closingRadius, corners, corridorPolygon, dashedArcs, dashedPath } from './strikes';

describe('the strike layer geometry', () => {
  it('closes the ring from the circle to the center until the first impact', () => {
    expect(closingRadius(25, 160, 160)).toBe(25);
    expect(closingRadius(25, 80, 160)).toBe(12.5);
    expect(closingRadius(25, 0, 160)).toBe(0);
    expect(closingRadius(25, 400, 160)).toBe(25);
    expect(closingRadius(25, 10, 0)).toBe(0);
  });

  it('draws a corridor as four corners around the line', () => {
    expect(corridorPolygon({ x: 0, y: 0 }, { x: 100, y: 0 }, 10)).toEqual([0, 5, 100, 5, 100, -5, 0, -5]);
    expect(corridorPolygon({ x: 1, y: 1 }, { x: 1, y: 1 }, 10)).toEqual([]);
    expect(corners([0, 5, 100, 5])).toEqual([
      { x: 0, y: 5 },
      { x: 100, y: 5 },
    ]);
  });

  it('dashes a circle and a closed outline', () => {
    const arcs = dashedArcs(4);
    expect(arcs).toHaveLength(4);
    expect(arcs[1]?.[0]).toBeCloseTo(Math.PI / 2);
    expect(arcs[1]?.[1]).toBeCloseTo((3 * Math.PI) / 4);
    const square = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ];
    const dashes = dashedPath(square, 6, 4, true);
    const drawn = dashes.reduce((sum, [a, b]) => sum + Math.hypot(b.x - a.x, b.y - a.y), 0);
    expect(drawn).toBeCloseTo(24);
    expect(dashes[0]).toEqual([
      { x: 0, y: 0 },
      { x: 6, y: 0 },
    ]);
  });
});
