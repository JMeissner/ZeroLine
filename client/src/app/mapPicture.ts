// The map as a picture for the minimap and the mission cards (plan M11.1, Decision 8): the
// terrain one pixel per cell, read back as a data URL, and each sector's cells as one SVG
// path of merged row runs. Built once per map. `ui` can't import `render`, so it's built
// here and handed over through the store.
import { decodeSectors, decodeTerrain, type Grid } from '../bridge/mapGrid';
import type { MapDef } from '../bridge/protocol';
import { roadCover, roadPath } from '../render/roads';
import { borders } from '../render/territory';
import { terrainPixels } from '../render/terrainPixels';
import type { MapPicture } from '../state/store';

/** Per sector (by index, `count` of them), its cells as an SVG path in cell units: each
 * row's runs of the sector's cells as one rectangle. */
export function sectorPaths(grid: Grid<number>, count: number): string[] {
  const paths: string[][] = Array.from({ length: count }, () => []);
  const { width, height, cells } = grid;
  for (let y = 0; y < height; y++) {
    let x = 0;
    while (x < width) {
      const sector = cells[y * width + x] ?? -1;
      let end = x + 1;
      while (end < width && cells[y * width + end] === sector) end++;
      paths[sector]?.push(`M${x} ${y}h${end - x}v1h${x - end}z`);
      x = end;
    }
  }
  return paths.map((p) => p.join(''));
}

/** The area (in cells) a path from `sectorPaths` covers: the sum of its runs. */
export function pathArea(path: string): number {
  let area = 0;
  for (const m of path.matchAll(/h(\d+)v1/g)) area += Number(m[1]);
  return area;
}

/** The terrain as a PNG data URL, one pixel per cell. */
function terrainUrl(map: MapDef): string {
  const terrain = decodeTerrain(map);
  const canvas = document.createElement('canvas');
  canvas.width = terrain.width;
  canvas.height = terrain.height;
  const context = canvas.getContext('2d');
  if (!context) return '';
  const image = context.createImageData(terrain.width, terrain.height);
  image.data.set(terrainPixels(terrain, undefined, roadCover(map)));
  context.putImageData(image, 0, 0);
  return canvas.toDataURL('image/png');
}

export function mapPicture(map: MapDef): MapPicture {
  const grid = decodeSectors(map);
  return {
    width: map.width,
    height: map.height,
    cellSize: map.cellSize,
    terrain: terrainUrl(map),
    roads: (map.roads ?? []).map((r) => ({ width: r.width / map.cellSize, path: roadPath(r, map.cellSize) })),
    sectors: sectorPaths(grid, map.sectors.length),
    borders: borders(grid).map((b) => ({
      a: b.a,
      b: b.b,
      path: b.segments.map((s) => `M${s.x0} ${s.y0}L${s.x1} ${s.y1}`).join(''),
    })),
  };
}
