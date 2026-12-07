// A line structure's geometry as the sim has it (`core/line.rs`, `StructureKind::pieces`):
// the cells a line between two cells stands on, its length, and the pieces it stands as.
// Integers only, so the client draws and prices exactly what the sim builds. Pure.
import type { Cell } from './protocol';

/** The cells a line from the centre of `a` to the centre of `b` passes through, in order
 * from `a`; each shares an edge with the next (through a corner, the cell along x first).
 * The same cells whichever end it's drawn from. */
export function lineCells(a: Cell, b: Cell): Cell[] {
  const flip = a.x > b.x || (a.x === b.x && a.y > b.y);
  const [start, end] = flip ? [b, a] : [a, b];
  const dx = Math.abs(end.x - start.x);
  const dy = Math.abs(end.y - start.y);
  const sx = Math.sign(end.x - start.x);
  const sy = Math.sign(end.y - start.y);
  const cells: Cell[] = [{ x: start.x, y: start.y }];
  let { x, y } = start;
  let nx = 0;
  let ny = 0;
  while (nx < dx || ny < dy) {
    if ((1 + 2 * nx) * dy <= (1 + 2 * ny) * dx) {
      x += sx;
      nx++;
    } else {
      y += sy;
      ny++;
    }
    cells.push({ x, y });
  }
  return flip ? cells.reverse() : cells;
}

/** How long a line from `a` to `b` is, in cells: the distance between their centres, rounded
 * down, plus the cell it starts on. */
export function lineLength(a: Cell, b: Cell): number {
  const dx = a.x - b.x;
  const dy = a.y - b.y;
  return isqrt(dx * dx + dy * dy) + 1;
}

/** One piece of a line: its run of the line's cells and its length (cells of length). */
export type LinePiece = { first: number; last: number; length: number };

/** The pieces a line stands as: pieces of `step` cells of length, a rest under `min` joining
 * the piece before it. */
export function linePieces(from: Cell, to: Cell, step: number, min: number): LinePiece[] {
  const total = lineLength(from, to);
  const runs: [number, number][] = [];
  for (let start = 0; start < total; ) {
    const end = Math.min(start + Math.max(step, 1) - 1, total - 1);
    runs.push([start, end]);
    start = end + 1;
  }
  const lastRun = runs[runs.length - 1];
  if (runs.length > 1 && lastRun && lastRun[1] - lastRun[0] + 1 < min) {
    runs.pop();
    const before = runs[runs.length - 1];
    if (before) before[1] = lastRun[1];
  }
  const n = lineCells(from, to).length;
  const cellOf = (l: number) => (total <= 1 ? 0 : Math.floor((l * (n - 1)) / (total - 1)));
  let first = 0;
  return runs.map(([a, b], i) => {
    const last = i + 1 === runs.length ? n - 1 : cellOf(b);
    const piece = { first, last, length: b - a + 1 };
    first = last + 1;
    return piece;
  });
}

function isqrt(v: number): number {
  let r = Math.floor(Math.sqrt(v));
  while (r * r > v) r--;
  while ((r + 1) * (r + 1) <= v) r++;
  return r;
}
