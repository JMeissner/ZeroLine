// Test helpers: small MapDefs built from rows, like the sim's TestMap.
import type { MapDef } from './protocol';

/** A map from terrain rows (`.` open, `=` road, `T` forest, `~` water, `f` ford, `^` hill)
 * and optional sector rows (sectors named `Sector A`, … by key). 2 m cells. Each sector's
 * rally point is the center of its first cell. */
export function testMap(terrain: string[], sectorRows?: string[]): MapDef {
  const width = terrain[0]?.length ?? 0;
  const sectorGrid = sectorRows ?? terrain.map(() => 'A'.repeat(width));
  const keys = [...new Set(sectorGrid.join(''))];
  return {
    name: 'Test map',
    cellSize: 2,
    width,
    height: terrain.length,
    legend: [
      { symbol: '.', terrain: 'open' },
      { symbol: '=', terrain: 'road' },
      { symbol: 'T', terrain: 'forest' },
      { symbol: '~', terrain: 'water' },
      { symbol: 'f', terrain: 'ford' },
      { symbol: '^', terrain: 'hill' },
    ],
    terrain,
    sectors: keys.map((key) => ({ key, name: `Sector ${key}` })),
    sectorGrid,
    destructibles: [],
    entries: [{ name: 'Entry', at: { x: 1, y: 1 } }],
    rallyPoints: keys.map((key) => {
      const i = sectorGrid.join('').indexOf(key);
      return { name: `Rally ${key}`, at: { x: ((i % width) + 0.5) * 2, y: (Math.floor(i / width) + 0.5) * 2 } };
    }),
  };
}
