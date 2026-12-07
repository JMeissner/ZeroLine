// A structure's footprint and price, as the sim's `StructureKind` has them, and the line a
// drag lays. Pure.
import { lineCells, lineLength, linePieces } from '../bridge/lines';
import type { CatalogStructure, Cell, Vec2 } from '../bridge/protocol';
import type { Side, StructureView } from '../bridge/snapshot';
import { cellOf } from './geometry';

/** A fixed shape's footprint in cells, turned 90° or not; a line's default length along x
 * (along y turned), one cell thick. */
export function structureSize(def: CatalogStructure, turned: boolean): { width: number; height: number } {
  const shape = def.shape;
  const [width, height] = shape.kind === 'fixed' ? [shape.width, shape.height] : [shape.length.default, 1];
  return turned ? { width: height, height: width } : { width, height };
}

/** What a placed structure cost: a fixed shape's piece, or its piece of a line by length. */
export function structureCost(def: CatalogStructure, s: StructureView): number {
  if (def.shape.kind === 'fixed' || s.shape.kind !== 'line') return def.cost;
  const { from, to, first, last } = s.shape;
  const piece = linePieces(from, to, def.shape.length.default, def.shape.length.min).find((p) => p.first === first && p.last === last);
  return def.cost * (piece?.length ?? last - first + 1);
}

/** The least one costs: a piece, or the shortest line. */
export function cheapest(def: CatalogStructure): number {
  return def.shape.kind === 'fixed' ? def.cost : def.cost * def.shape.length.min;
}

/** A line laid by a drag: its end cells, its length (cells) and price. */
export type Line = { from: Cell; to: Cell; length: number; cost: number };

/** Angles a snapped drag takes: steps of 15°. */
const SNAP = Math.PI / 12;

/**
 * The line a drag from `from` to `to` (m) lays: from `start` (the start cell, or an own line's
 * end it snapped to) toward the pointer, at any angle (in steps of 15° when `snap`), as long
 * as the drag within the line's bounds and what `budget` pays for (never under its shortest).
 * None for a fixed shape.
 */
export function lineAlong(def: CatalogStructure, from: Vec2, to: Vec2, cellSize: number, budget: number, start: Cell = cellOf(from, cellSize), snap = false): Line | undefined {
  const shape = def.shape;
  if (shape.kind !== 'line') return undefined;
  const end = cellOf(to, cellSize);
  let dx = end.x - start.x;
  let dy = end.y - start.y;
  if (snap && (dx !== 0 || dy !== 0)) {
    const angle = Math.round(Math.atan2(dy, dx) / SNAP) * SNAP;
    const reach = Math.hypot(dx, dy);
    dx = Math.cos(angle) * reach;
    dy = Math.sin(angle) * reach;
  }
  const affordable = def.cost > 0 ? Math.floor(budget / def.cost) : shape.length.max;
  const wanted = Math.round(Math.hypot(dx, dy)) + 1;
  const length = Math.max(shape.length.min, Math.min(wanted, shape.length.max, affordable));
  const target = lineEndAt(start, dx, dy, length);
  const actual = lineLength(start, target);
  return { from: start, to: target, length: actual, cost: def.cost * actual };
}

/** The cell along the heading (`dx`, `dy`) from `start` whose line from `start` is `length`
 * long, or the nearest under it (along x without a heading). Never off the map's top or left. */
export function lineEndAt(start: Cell, dx: number, dy: number, length: number): Cell {
  const reach = Math.hypot(dx, dy);
  const [ux, uy] = reach > 0 ? [dx / reach, dy / reach] : [1, 0];
  const at = (r: number): Cell => ({ x: Math.max(0, start.x + Math.round(ux * r)), y: Math.max(0, start.y + Math.round(uy * r)) });
  let best = start;
  for (let r = 0; r <= length; r += 0.25) {
    const c = at(r);
    const l = lineLength(start, c);
    if (l > length) break;
    best = c;
    if (l === length) break;
  }
  return best;
}

/** How near (cells) the start of a drag must be to an own line's end to go on from it. */
const SNAP_CELLS = 1.5;

/** The end of one of `side`'s lines of `def` nearest `at`, if one is within reach: a new line
 * of the same kind may start on it, and goes on from it. */
export function lineEndNear(structures: readonly StructureView[], def: number, side: Side, at: Cell): Cell | undefined {
  let best: Cell | undefined;
  let bestDistance = SNAP_CELLS;
  for (const s of structures) {
    if (s.def !== def || s.side !== side || s.shape.kind !== 'line') continue;
    const { from, to, first, last } = s.shape;
    const ends = [first === 0 ? from : undefined, last === lineCells(from, to).length - 1 ? to : undefined];
    for (const end of ends) {
      if (!end) continue;
      const d = Math.hypot(end.x - at.x, end.y - at.y);
      if (d <= bestDistance) {
        best = end;
        bestDistance = d;
      }
    }
  }
  return best;
}

/** The end cells of a placed piece of a line: the first and last cells of its run. */
export function pieceEnds(s: StructureView): [Cell, Cell] | undefined {
  if (s.shape.kind !== 'line') return undefined;
  const cells = lineCells(s.shape.from, s.shape.to);
  const a = cells[s.shape.first];
  const b = cells[Math.min(s.shape.last, cells.length - 1)];
  return a && b ? [a, b] : undefined;
}
