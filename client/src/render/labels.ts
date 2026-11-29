// Where to put a sector's name: the cell nearest the sector's centroid that lies inside it.
// (The centroid itself can be outside, for a U-shaped sector.)
import type { Grid } from '../bridge/mapGrid';

export type CellPoint = { x: number; y: number };

/** For each sector index `0..count`, its label cell, or undefined for a sector with no cells. */
export function labelCells(sectors: Grid<number>, count: number): (CellPoint | undefined)[] {
  const { width, cells } = sectors;
  const sums = Array.from({ length: count }, () => ({ x: 0, y: 0, n: 0 }));
  cells.forEach((s, i) => {
    const sum = sums[s];
    if (!sum) return;
    sum.x += i % width;
    sum.y += Math.floor(i / width);
    sum.n += 1;
  });

  const best: { cell: CellPoint; distance: number }[] = [];
  cells.forEach((s, i) => {
    const sum = sums[s];
    if (!sum) return;
    const x = i % width;
    const y = Math.floor(i / width);
    const distance = (x - sum.x / sum.n) ** 2 + (y - sum.y / sum.n) ** 2;
    const current = best[s];
    if (!current || distance < current.distance) best[s] = { cell: { x, y }, distance };
  });
  return sums.map((_, s) => best[s]?.cell);
}
