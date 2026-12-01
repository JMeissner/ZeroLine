// The enemy's approaches in prep (plan M11.1, Decision 9): one broad arrow per entry road
// the first wave uses, from the entry toward the defender's ground, stopping short of it.
// Pure: no Pixi here.
import type { Grid } from '../bridge/mapGrid';
import { arrowPolygon, type Point } from './intel';

/** One entry the first wave uses: from the entry (m) toward `to`, the nearest point of the
 * defender's starting ground; `label` is the road's name. */
export type Approach = { entry: string; from: Point; to: Point; label: string; armor: boolean };

/** How far short of the defender's ground an arrow stops, m, so its tip doesn't cover the
 * bank. */
export const APPROACH_SHORT_M = 24;

/** The center of the cell nearest `from` (m) whose sector is in `sectors`. */
export function nearestCellIn(grid: Grid<number>, sectors: ReadonlySet<number>, from: Point, cellSize: number): Point | undefined {
  let best: Point | undefined;
  let bestD = Infinity;
  const { width, height, cells } = grid;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (!sectors.has(cells[y * width + x] ?? -1)) continue;
      const p = { x: (x + 0.5) * cellSize, y: (y + 0.5) * cellSize };
      const d = (p.x - from.x) ** 2 + (p.y - from.y) ** 2;
      if (d < bestD) {
        bestD = d;
        best = p;
      }
    }
  }
  return best;
}

/** Where the arrow from `from` to `to` ends: `short` m before `to`, but never behind
 * `from`. */
export function approachTip(from: Point, to: Point, short = APPROACH_SHORT_M): Point {
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  if (length === 0) return { ...to };
  const along = Math.max(0, length - short) / length;
  return { x: from.x + (to.x - from.x) * along, y: from.y + (to.y - from.y) * along };
}

/** The approach's arrow as a flat polygon (`width` and `head` in m). */
export function approachPolygon(approach: Approach, width: number, head: number, short = APPROACH_SHORT_M): number[] {
  return arrowPolygon(approach.from, approachTip(approach.from, approach.to, short), width, head);
}
