import { describe, expect, it } from 'vitest';
import { extent, FRAME_H, FRAME_W, MARKERS, markerPlacement, silhouette } from './markers';

describe('infantry markers', () => {
  it('sit just above the dot, wider than it and lower than it, and scale with it', () => {
    const { dy, scale } = markerPlacement(1);
    const width = FRAME_W * scale;
    const height = FRAME_H * scale;
    expect(width).toBeCloseTo(1.6);
    expect(height).toBeCloseTo(0.7);
    // Its bottom edge is above the dot's top, but close to it.
    const bottom = dy + height / 2;
    expect(bottom).toBeLessThan(-0.5);
    expect(bottom).toBeGreaterThan(-0.8);
    // A pinned soldier's smaller dot gets a smaller marker, as close.
    const small = markerPlacement(0.75);
    expect(small.scale).toBeCloseTo(scale * 0.75);
    expect(small.dy).toBeCloseTo(dy * 0.75);
  });

  it('draws every silhouette inside its frame, centered, at its own width', () => {
    const widths = Object.fromEntries(
      MARKERS.map((m) => {
        const { min, max } = extent(m);
        expect(min).toBeGreaterThanOrEqual(0);
        expect(max).toBeLessThanOrEqual(FRAME_W);
        expect((min + max) / 2).toBeCloseTo(FRAME_W / 2);
        for (const polygon of silhouette(m)) {
          for (const y of polygon.filter((_, i) => i % 2 === 1)) {
            expect(y).toBeGreaterThanOrEqual(0);
            expect(y).toBeLessThanOrEqual(FRAME_H);
          }
        }
        return [m, (max - min) / FRAME_W];
      }),
    );
    expect(widths).toEqual({ mg: 1, launcher: 1, smg: expect.closeTo(0.6, 1), spade: expect.closeTo(0.8, 1), scope: 1, mortar: expect.closeTo(0.56, 2), binoculars: 0.5, manpad: 0.875 });
  });
});
