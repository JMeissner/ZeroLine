// Terrain → RGBA pixels, one per cell, for a single nearest-neighbour texture.
import type { Terrain } from '../bridge/protocol';
import type { Grid } from '../bridge/mapGrid';
import { TERRAIN_COLORS } from './palette';

export function terrainPixels(terrain: Grid<Terrain>, colors: Record<Terrain, number> = TERRAIN_COLORS): Uint8Array {
  const pixels = new Uint8Array(terrain.cells.length * 4);
  terrain.cells.forEach((t, i) => {
    const color = colors[t];
    pixels[4 * i] = (color >> 16) & 0xff;
    pixels[4 * i + 1] = (color >> 8) & 0xff;
    pixels[4 * i + 2] = color & 0xff;
    pixels[4 * i + 3] = 0xff;
  });
  return pixels;
}
