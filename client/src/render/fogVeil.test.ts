import { describe, expect, it } from 'vitest';
import { FOG_ALPHA } from './palette';
import { FogVeil, TEXELS_PER_CELL as S } from './fogVeil';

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

/** A veil on 4 m cells. */
function painted(width: number, height: number, seen: (x: number, y: number) => boolean): FogVeil {
  const veil = new FogVeil({ width, height, cellSize: 4 });
  veil.paint(fog(width, height, seen));
  return veil;
}

function alpha(veil: FogVeil, u: number, v: number): number {
  return veil.pixels[4 * (v * veil.width + u) + 3]! / 255;
}

const veiled = (veil: FogVeil, u: number, v: number) => alpha(veil, u, v) > FOG_ALPHA / 2;

/** The first texel column in row `v` that is veiled, from the left. */
function edgeInRow(veil: FogVeil, v: number): number {
  let u = 0;
  while (u < veil.width && !veiled(veil, u, v)) u++;
  return u;
}

describe('FogVeil', () => {
  it('has TEXELS_PER_CELL texels per sight cell', () => {
    const veil = painted(5, 3, () => true);
    expect([veil.width, veil.height]).toEqual([5 * S, 3 * S]);
    expect(veil.pixels.length).toBe(5 * S * 3 * S * 4);
  });

  it('is clear where everything is seen and veiled where nothing is', () => {
    expect(painted(6, 4, () => true).pixels.every((p) => p === 0)).toBe(true);
    const hidden = painted(6, 4, () => false);
    for (let v = 0; v < hidden.height; v++) {
      for (let u = 0; u < hidden.width; u++) expect(alpha(hidden, u, v)).toBeCloseTo(FOG_ALPHA, 2);
    }
  });

  it('keeps a straight edge straight, on the cell edge', () => {
    const veil = painted(16, 6, (x) => x < 8);
    for (let v = 0; v < veil.height; v++) expect(edgeInRow(veil, v)).toBe(8 * S);
    expect(alpha(veil, 4 * S, 0)).toBe(0);
    expect(alpha(veil, 12 * S, 0)).toBeCloseTo(FOG_ALPHA, 2);
  });

  it('turns a staircase into a slope', () => {
    // Seen left of an edge that steps one cell right every four rows: on the grid, a step of
    // 4·S texels every 4·S rows.
    const veil = painted(32, 32, (x, y) => x < 8 + Math.floor(y / 4));
    for (let v = 6 * S; v < 26 * S; v++) {
      expect(Math.abs(edgeInRow(veil, v + 1) - edgeInRow(veil, v))).toBeLessThanOrEqual(1);
    }
  });

  it('draws a seen disc round', () => {
    const [cx, cy, radius] = [20, 20, 10];
    const veil = painted(40, 40, (x, y) => (x - cx) ** 2 + (y - cy) ** 2 < radius * radius);
    const center = { u: (cx + 0.5) * S, v: (cy + 0.5) * S };
    const reach: number[] = [];
    for (let angle = 0; angle < 2 * Math.PI; angle += Math.PI / 16) {
      let r = 0;
      while (!veiled(veil, Math.floor(center.u + r * Math.cos(angle)), Math.floor(center.v + r * Math.sin(angle)))) r += 0.25;
      reach.push(r);
    }
    expect(Math.max(...reach) - Math.min(...reach)).toBeLessThan(0.75 * S);
    expect(alpha(veil, center.u, center.v)).toBe(0);
  });
});
