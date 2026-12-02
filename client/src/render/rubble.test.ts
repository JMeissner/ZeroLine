import { describe, expect, it } from 'vitest';
import { rubbleChunks } from './rubble';

const patch = { x: 320, y: 176, width: 12, height: 12 };

describe('rubbleChunks', () => {
  it('scatters debris inside the patch only', () => {
    const chunks = rubbleChunks(patch, 3);
    expect(chunks.length).toBeGreaterThan(40);
    for (const { points } of chunks) {
      expect(points.length === 6 || points.length === 8).toBe(true);
      points.forEach((v, i) => {
        const [lo, size] = i % 2 === 0 ? [patch.x, patch.width] : [patch.y, patch.height];
        expect(v).toBeGreaterThanOrEqual(lo);
        expect(v).toBeLessThanOrEqual(lo + size);
      });
    }
  });

  it('draws the same rubble for the same building, other rubble for another', () => {
    expect(rubbleChunks(patch, 3)).toEqual(rubbleChunks(patch, 3));
    expect(rubbleChunks(patch, 4)).not.toEqual(rubbleChunks(patch, 3));
  });

  it('mixes the shades', () => {
    const shades = new Set(rubbleChunks(patch, 0).map((c) => c.shade));
    expect(shades).toEqual(new Set(['stone', 'dark', 'brick']));
  });
});
