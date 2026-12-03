import { describe, expect, it } from 'vitest';
import riverTownMap from '../../../content/maps/river-town.json';
import { decodeSectors } from '../bridge/mapGrid';
import type { MapDef } from '../bridge/protocol';
import { pathArea, sectorPaths } from './mapPicture';

describe('the sector paths', () => {
  it('cover each of River town’s sectors exactly', () => {
    const map = riverTownMap as unknown as MapDef;
    const grid = decodeSectors(map);
    const paths = sectorPaths(grid, map.sectors.length);
    paths.forEach((path, sector) => {
      expect(pathArea(path)).toBe(grid.cells.filter((c) => c === sector).length);
    });
    expect(paths.reduce((n, p) => n + pathArea(p), 0)).toBe(map.width * map.height);
  });
});
