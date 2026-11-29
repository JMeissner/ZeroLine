// Decodes a map's grids (rows of one-character symbols) into flat, row-major arrays.
// The sim has already validated the map; these checks only guard against a mismatch.
import type { MapDef, Terrain } from './protocol';

/** A row-major grid of cells: the cell at (x, y) is `cells[y * width + x]`. */
export type Grid<T> = { width: number; height: number; cells: T[] };

/** Reads `rows` of symbols through `lookup`. Throws on a wrong row or an unknown symbol. */
export function decodeRows<T>(rows: readonly string[], width: number, height: number, lookup: ReadonlyMap<string, T>): Grid<T> {
  if (rows.length !== height) throw new Error(`map has ${rows.length} rows, expected ${height}`);
  const cells: T[] = [];
  rows.forEach((row, y) => {
    if (row.length !== width) throw new Error(`map row ${y} has ${row.length} cells, expected ${width}`);
    for (let x = 0; x < width; x++) {
      const symbol = row.charAt(x);
      const value = lookup.get(symbol);
      if (value === undefined) throw new Error(`map tile (${x}, ${y}): unknown symbol "${symbol}"`);
      cells.push(value);
    }
  });
  return { width, height, cells };
}

export function decodeTerrain(map: MapDef): Grid<Terrain> {
  const legend = new Map(map.legend.map((entry) => [entry.symbol, entry.terrain]));
  return decodeRows(map.terrain, map.width, map.height, legend);
}

/** Each cell's sector, as an index into `map.sectors`. */
export function decodeSectors(map: MapDef): Grid<number> {
  const keys = new Map(map.sectors.map((sector, i) => [sector.key, i]));
  return decodeRows(map.sectorGrid, map.width, map.height, keys);
}
