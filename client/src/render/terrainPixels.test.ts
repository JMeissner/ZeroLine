import { describe, expect, it } from 'vitest';
import { decodeTerrain } from '../bridge/mapGrid';
import { testMap } from '../bridge/testMaps';
import { TERRAIN_COLORS } from './palette';
import { terrainPixels } from './terrainPixels';

describe('terrainPixels', () => {
  it('writes the palette color of each cell at its offset, opaque', () => {
    const pixels = terrainPixels(decodeTerrain(testMap(['.~', 'T^'])));
    expect(pixels.length).toBe(16);
    const at = (i: number) => (pixels[4 * i]! << 16) | (pixels[4 * i + 1]! << 8) | pixels[4 * i + 2]!;
    expect([at(0), at(1), at(2), at(3)]).toEqual([
      TERRAIN_COLORS.open,
      TERRAIN_COLORS.water,
      TERRAIN_COLORS.forest,
      TERRAIN_COLORS.hill,
    ]);
    expect([pixels[3], pixels[7], pixels[11], pixels[15]]).toEqual([255, 255, 255, 255]);
  });
});

describe('terrainPixels with roads', () => {
  it('draws a road cell under a line as open, and a painted road cell off every line as road', () => {
    const map = testMap(['==', '..']);
    const covered = [true, false, false, false];
    const pixels = terrainPixels(decodeTerrain(map), TERRAIN_COLORS, covered);
    const at = (i: number) => (pixels[4 * i]! << 16) | (pixels[4 * i + 1]! << 8) | pixels[4 * i + 2]!;
    expect([at(0), at(1)]).toEqual([TERRAIN_COLORS.open, TERRAIN_COLORS.road]);
  });
});
