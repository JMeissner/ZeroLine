import { describe, expect, it } from 'vitest';
import { blurFragment, hiddenTexels, veilShape } from './fogVeil';

/** A fog bitset for a `width` × `height` grid, seen where `seen(x, y)`. */
function fog(width: number, height: number, seen: (x: number, y: number) => boolean): Uint32Array {
  const words = new Uint32Array(Math.ceil((width * height) / 32));
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = y * width + x;
      if (seen(x, y)) words[i >>> 5]! |= 1 << (i & 31);
    }
  }
  return words;
}

describe('veilShape', () => {
  it('blurs 6 m and reaches three standard deviations', () => {
    expect(veilShape({ width: 10, height: 10, cellSize: 4 })).toMatchObject({ sigma: 1.5, radius: 5 });
    expect(veilShape({ width: 10, height: 10, cellSize: 2 })).toMatchObject({ sigma: 3, radius: 9 });
  });

  it('fades the edge in around the half-way contour, over about 4 m', () => {
    for (const cellSize of [2, 4, 8]) {
      const { sigma, from, to } = veilShape({ width: 10, height: 10, cellSize });
      expect((from + to) / 2).toBeCloseTo(0.5, 9);
      // Across a straight edge the field rises 1 / (σ √(2π)) per cell: the fade is 4 m wide.
      expect(((to - from) * sigma * Math.sqrt(2 * Math.PI)) * cellSize).toBeCloseTo(4, 9);
    }
  });
});

describe('hiddenTexels', () => {
  it('is red where hidden, black where seen, opaque everywhere', () => {
    const grid = { width: 5, height: 3, cellSize: 4 };
    const out = new Uint8Array(5 * 3 * 4);
    hiddenTexels(fog(5, 3, (x, y) => x === 1 || y === 2), grid, out);
    for (let y = 0; y < 3; y++) {
      for (let x = 0; x < 5; x++) {
        const i = 4 * (y * 5 + x);
        expect(out[i]).toBe(x === 1 || y === 2 ? 0 : 255);
        expect(out[i + 3]).toBe(255);
      }
    }
  });
});

describe('blurFragment', () => {
  it('reaches the given radius', () => {
    expect(blurFragment(5)).toContain('const int RADIUS = 5;');
  });
});
