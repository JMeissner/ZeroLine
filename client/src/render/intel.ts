// The pure parts of the intel arrow: where it ends (the target sector's cell nearest the
// staging point), its polygon, the dashes of a gathering's arrow, and how an attack's arrow
// fades. No Pixi here.
import type { Grid } from '../bridge/mapGrid';

export type Point = { x: number; y: number };

/** The center of the cell of `sector` nearest `from` (m), or undefined if it has none. */
export function nearestCellOf(grid: Grid<number>, sector: number, from: Point, cellSize: number): Point | undefined {
  let best: Point | undefined;
  let bestD = Infinity;
  const { width, height, cells } = grid;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (cells[y * width + x] !== sector) continue;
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

/** The unit vector from `a` to `b` and the distance (a zero vector for the same point). */
function direction(a: Point, b: Point): { dx: number; dy: number; length: number } {
  const length = Math.hypot(b.x - a.x, b.y - a.y);
  return length === 0 ? { dx: 0, dy: 0, length } : { dx: (b.x - a.x) / length, dy: (b.y - a.y) / length, length };
}

/** A broad arrow from `from` to `to` (its tip): a shaft `width` wide and a head `head` long
 * and twice the shaft's width, as a flat polygon `[x0, y0, x1, y1, …]`. A head longer than
 * the arrow becomes the whole arrow. */
export function arrowPolygon(from: Point, to: Point, width: number, head: number): number[] {
  const { dx, dy, length } = direction(from, to);
  const h = Math.min(head, length);
  const nx = -dy;
  const ny = dx;
  const neck = { x: to.x - dx * h, y: to.y - dy * h };
  const w = width / 2;
  return [
    from.x + nx * w,
    from.y + ny * w,
    neck.x + nx * w,
    neck.y + ny * w,
    neck.x + nx * width,
    neck.y + ny * width,
    to.x,
    to.y,
    neck.x - nx * width,
    neck.y - ny * width,
    neck.x - nx * w,
    neck.y - ny * w,
    from.x - nx * w,
    from.y - ny * w,
  ];
}

/** The dashes of the line from `from` to `to`: pieces `dash` long with `gap` between, the
 * first starting at `from`, the last cut at `to`. */
export function dashes(from: Point, to: Point, dash: number, gap: number): [Point, Point][] {
  const { dx, dy, length } = direction(from, to);
  const out: [Point, Point][] = [];
  if (dash <= 0) return out;
  for (let s = 0; s < length; s += dash + gap) {
    const e = Math.min(s + dash, length);
    out.push([
      { x: from.x + dx * s, y: from.y + dy * s },
      { x: from.x + dx * e, y: from.y + dy * e },
    ]);
  }
  return out;
}

/** How strongly an attack's arrow shows `ticks` after the attack went in: 1, fading to 0
 * over the last third of `fadeTicks` (it's news, not a plan any more). */
export function attackFade(ticks: number, fadeTicks: number): number {
  if (ticks <= 0) return 1;
  if (ticks >= fadeTicks) return 0;
  const start = (fadeTicks * 2) / 3;
  return ticks <= start ? 1 : 1 - (ticks - start) / (fadeTicks - start);
}

/** A slow pulse between `low` and 1, `period` ms long. */
export function pulse(now: number, period: number, low: number): number {
  return low + (1 - low) * (0.5 + 0.5 * Math.cos((2 * Math.PI * now) / period));
}
