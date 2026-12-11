// Cells under the pointer: drags snapped to cell rectangles, footprints at a cell. Pure.
import type { Cell, CellArea, Vec2 } from '../bridge/protocol';

/** A drag shorter than this many cells is a click. */
export const DRAG_CELLS = 1.5;

export function cellOf(at: Vec2, cellSize: number): Cell {
  return { x: Math.floor(at.x / cellSize), y: Math.floor(at.y / cellSize) };
}

/** Whether the pointer moved far enough from `from` to `to` to be a drag. */
export function isDrag(from: Vec2, to: Vec2, cellSize: number): boolean {
  return Math.hypot(to.x - from.x, to.y - from.y) >= DRAG_CELLS * cellSize;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);

/** The cells a drag from `a` to `b` covers, both ends included, whichever way it went,
 * clipped to the map (`width × height` cells). */
export function dragArea(a: Vec2, b: Vec2, cellSize: number, width: number, height: number): CellArea {
  const p = cellOf(a, cellSize);
  const q = cellOf(b, cellSize);
  const x0 = clamp(Math.min(p.x, q.x), 0, width - 1);
  const y0 = clamp(Math.min(p.y, q.y), 0, height - 1);
  const x1 = clamp(Math.max(p.x, q.x), 0, width - 1);
  const y1 = clamp(Math.max(p.y, q.y), 0, height - 1);
  return { x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1 };
}

/** A `width × height` footprint centered on the cell under `at`. Its top-left cell is
 * what a `build` names. */
export function footprintAt(at: Vec2, width: number, height: number, cellSize: number): CellArea {
  const c = cellOf(at, cellSize);
  return { x: c.x - Math.floor((width - 1) / 2), y: c.y - Math.floor((height - 1) / 2), width, height };
}

/** The middle of `area`, m. */
export function areaCenter(area: CellArea, cellSize: number): Vec2 {
  return { x: (area.x + area.width / 2) * cellSize, y: (area.y + area.height / 2) * cellSize };
}

/** Where a zone of `area`'s size goes when its squad is sent to `to`: centered on `to`'s
 * cell and moved inside the map (`width × height` cells), as the sim's `relocate` does. */
export function relocatedArea(area: CellArea, to: Vec2, cellSize: number, width: number, height: number): CellArea {
  const c = cellOf(to, cellSize);
  const place = (cell: number, side: number, map: number) => Math.min(Math.max(cell - Math.floor(side / 2), 0), Math.max(map - side, 0));
  return { x: place(c.x, area.width, width), y: place(c.y, area.height, height), width: area.width, height: area.height };
}

/** `area` cut into `n` strips across its long side, as equal as whole cells allow (fewer
 * when it has fewer cells along that side). */
export function splitArea(area: CellArea, n: number): CellArea[] {
  const along = area.width >= area.height ? 'x' : 'y';
  const length = along === 'x' ? area.width : area.height;
  const parts = Math.max(1, Math.min(n, length));
  const strips: CellArea[] = [];
  for (let i = 0; i < parts; i++) {
    const start = Math.round((i * length) / parts);
    const end = Math.round(((i + 1) * length) / parts);
    strips.push(
      along === 'x'
        ? { x: area.x + start, y: area.y, width: end - start, height: area.height }
        : { x: area.x, y: area.y + start, width: area.width, height: end - start },
    );
  }
  return strips;
}

export function areaContains(area: CellArea, cell: Cell): boolean {
  return cell.x >= area.x && cell.x < area.x + area.width && cell.y >= area.y && cell.y < area.y + area.height;
}

/** Whether every cell of `area` passes `test` (false for cells off the map's edge). */
export function everyCell(area: CellArea, test: (x: number, y: number) => boolean): boolean {
  if (area.x < 0 || area.y < 0) return false;
  for (let y = area.y; y < area.y + area.height; y++) {
    for (let x = area.x; x < area.x + area.width; x++) if (!test(x, y)) return false;
  }
  return true;
}

/** The end of a line from `from` toward `toward`, `length` m long (`from` itself without a
 * heading). */
export function lineEnd(from: Vec2, toward: Vec2, length: number): Vec2 {
  const d = Math.hypot(toward.x - from.x, toward.y - from.y);
  if (d === 0) return from;
  return { x: from.x + ((toward.x - from.x) / d) * length, y: from.y + ((toward.y - from.y) / d) * length };
}
