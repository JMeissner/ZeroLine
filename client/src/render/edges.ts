// Borders between cells of different value, as line segments in cell units, with runs
// along a row or column merged into one segment. Used for sector borders and hill contours.
import type { Grid } from '../bridge/mapGrid';

/** A line from (x0, y0) to (x1, y1), in cells. */
export type Segment = { x0: number; y0: number; x1: number; y1: number };

export function edges<T>(grid: Grid<T>): Segment[] {
  const { width, height, cells } = grid;
  const at = (x: number, y: number) => cells[y * width + x];
  const segments: Segment[] = [];

  // Horizontal borders: between row y − 1 and row y, along x.
  for (let y = 1; y < height; y++) {
    let start = -1;
    for (let x = 0; x <= width; x++) {
      const border = x < width && at(x, y - 1) !== at(x, y);
      if (border && start < 0) start = x;
      if (!border && start >= 0) {
        segments.push({ x0: start, y0: y, x1: x, y1: y });
        start = -1;
      }
    }
  }
  // Vertical borders: between column x − 1 and column x, along y.
  for (let x = 1; x < width; x++) {
    let start = -1;
    for (let y = 0; y <= height; y++) {
      const border = y < height && at(x - 1, y) !== at(x, y);
      if (border && start < 0) start = y;
      if (!border && start >= 0) {
        segments.push({ x0: x, y0: start, x1: x, y1: y });
        start = -1;
      }
    }
  }
  return segments;
}
