// Terrain → RGBA pixels, one per cell, for a single nearest-neighbour texture. A road cell
// under a road's line (`covered`, from `roadCover`) is drawn as open ground: the line is
// stroked over it.
import type { Terrain } from '../bridge/protocol';
import type { Grid } from '../bridge/mapGrid';
import { TERRAIN_COLORS } from './palette';

export function terrainPixels(
  terrain: Grid<Terrain>,
  colors: Record<Terrain, number> = TERRAIN_COLORS,
  covered: readonly boolean[] = [],
): Uint8Array {
  const pixels = new Uint8Array(terrain.cells.length * 4);
  terrain.cells.forEach((t, i) => {
    const color = colors[t === 'road' && covered[i] ? 'open' : t];
    pixels[4 * i] = (color >> 16) & 0xff;
    pixels[4 * i + 1] = (color >> 8) & 0xff;
    pixels[4 * i + 2] = color & 0xff;
    pixels[4 * i + 3] = 0xff;
  });
  return pixels;
}
