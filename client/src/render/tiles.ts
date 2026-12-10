// Which tiles of the map's drawing to show (`MapTiles`): pure, so it's tested without Pixi.
// A level's tiles are drawn at 2^level px per meter; each is TILE_PX square. The level
// shown is the first at least as dense as the screen, so a tile is shrunk by at most half
// and never magnified.
import type { Rect, Size } from './camera';

/** A tile's side, px. */
export const TILE_PX = 512;
/** The coarsest level shows the whole map within this many px along its longer side. */
const BASE_PX = 2048;

export type Tile = { level: number; col: number; row: number };

/** px per meter at `level`. */
export function levelScale(level: number): number {
  return 2 ** level;
}

/** The level for a screen of `pxPerM` device px per meter. */
export function levelFor(pxPerM: number): number {
  // The epsilon keeps an exact power of two on its own level; `+ 0` turns -0 into 0.
  return Math.ceil(Math.log2(pxPerM) - 1e-9) + 0;
}

/** The coarsest level, drawn first and always shown under the others: the whole map in a
 * few tiles. */
export function baseLevel(bounds: Size): number {
  return Math.floor(Math.log2(BASE_PX / Math.max(bounds.width, bounds.height)));
}

/** A tile's side, m. */
export function tileMeters(level: number): number {
  return TILE_PX / levelScale(level);
}

/** The area a tile covers, m. */
export function tileRect({ level, col, row }: Tile): Rect {
  const side = tileMeters(level);
  return { x: col * side, y: row * side, width: side, height: side };
}

export function tileKey({ level, col, row }: Tile): string {
  return `${level}:${col}:${row}`;
}

/** The tiles of `level` that overlap `area` (m) within the map's bounds, nearest to the
 * area's center first. */
export function tilesIn(level: number, area: Rect, bounds: Size): Tile[] {
  const side = tileMeters(level);
  const x0 = Math.max(0, area.x);
  const y0 = Math.max(0, area.y);
  const x1 = Math.min(bounds.width, area.x + area.width);
  const y1 = Math.min(bounds.height, area.y + area.height);
  if (x1 <= x0 || y1 <= y0) return [];
  const tiles: Tile[] = [];
  for (let row = Math.floor(y0 / side); row < Math.ceil(y1 / side); row++) {
    for (let col = Math.floor(x0 / side); col < Math.ceil(x1 / side); col++) tiles.push({ level, col, row });
  }
  const cx = area.x + area.width / 2;
  const cy = area.y + area.height / 2;
  const distance = (t: Tile) => Math.hypot((t.col + 0.5) * side - cx, (t.row + 0.5) * side - cy);
  return tiles.sort((a, b) => distance(a) - distance(b));
}
