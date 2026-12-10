import { describe, expect, it } from 'vitest';
import { baseLevel, levelFor, levelScale, TILE_PX, tileKey, tileMeters, tileRect, tilesIn } from './tiles';

describe('levelFor', () => {
  it('picks the first level at least as dense as the screen', () => {
    expect(levelFor(1)).toBe(0);
    expect(levelFor(1.01)).toBe(1);
    expect(levelFor(12)).toBe(4);
    expect(levelFor(0.625)).toBe(0);
    expect(levelFor(0.5)).toBe(-1);
  });

  it('never magnifies a tile, and shrinks it by at most half', () => {
    for (const pxPerM of [0.3, 0.5, 0.7, 1, 1.5, 3, 7.9, 12, 24]) {
      const shrink = pxPerM / levelScale(levelFor(pxPerM));
      expect(shrink).toBeLessThanOrEqual(1);
      expect(shrink).toBeGreaterThan(0.5);
    }
  });
});

describe('baseLevel', () => {
  it('fits the whole map within 2048 px', () => {
    // Hochdorf: 3,072 m wide → half a pixel per meter, 1,536 px.
    expect(baseLevel({ width: 3072, height: 1660 })).toBe(-1);
    // River town: 640 m → two pixels per meter, 1,280 px.
    expect(baseLevel({ width: 640, height: 400 })).toBe(1);
    for (const bounds of [{ width: 3072, height: 1660 }, { width: 640, height: 400 }, { width: 900, height: 2100 }]) {
      const px = Math.max(bounds.width, bounds.height) * levelScale(baseLevel(bounds));
      expect(px).toBeLessThanOrEqual(2048);
      expect(px).toBeGreaterThan(1024);
    }
  });
});

describe('tiles', () => {
  it('cover TILE_PX at their level', () => {
    expect(tileMeters(0)).toBe(TILE_PX);
    expect(tileMeters(2)).toBe(TILE_PX / 4);
    expect(tileRect({ level: 1, col: 2, row: 3 })).toEqual({ x: 512, y: 768, width: 256, height: 256 });
    expect(tileKey({ level: -1, col: 2, row: 0 })).toBe('-1:2:0');
  });

  it('in an area are those overlapping it within the map, nearest the middle first', () => {
    const bounds = { width: 1000, height: 600 };
    // Level 1: 256 m tiles; the map is 4 × 3 of them.
    const all = tilesIn(1, { x: -100, y: -100, width: 2000, height: 2000 }, bounds);
    expect(all).toHaveLength(12);
    const some = tilesIn(1, { x: 300, y: 10, width: 100, height: 100 }, bounds);
    expect(some).toEqual([{ level: 1, col: 1, row: 0 }]);
    const two = tilesIn(1, { x: 250, y: 10, width: 300, height: 10 }, bounds);
    // Centered at 400 m: column 1 (256–512 m), then 2, then 0.
    expect(two.map((t) => t.col)).toEqual([1, 2, 0]);
  });

  it('in an area off the map are none', () => {
    expect(tilesIn(0, { x: 2000, y: 0, width: 10, height: 10 }, { width: 1000, height: 600 })).toEqual([]);
  });

  it('come nearest first', () => {
    const tiles = tilesIn(1, { x: 0, y: 0, width: 1000, height: 600 }, { width: 1000, height: 600 });
    const mid = { x: 500, y: 300 };
    const d = tiles.map((t) => {
      const r = tileRect(t);
      return Math.hypot(r.x + r.width / 2 - mid.x, r.y + r.height / 2 - mid.y);
    });
    expect(d).toEqual([...d].sort((a, b) => a - b));
  });
});
