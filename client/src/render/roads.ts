// Roads as lines (plan M11.2, Decision 5): the map's `roads` are polylines in meters. The
// importer paints every cell whose center lies within `width / 2` of a line as road; the
// renderer strokes the lines smooth over the terrain and draws those cells as open ground,
// so the staircase of road cells doesn't show at the stroke's edges.
import type { MapDef, RoadDef } from '../bridge/protocol';

/** The distance from `p` to the segment `a`–`b`. */
function distance(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const length = dx * dx + dy * dy;
  const t = length === 0 ? 0 : Math.min(1, Math.max(0, ((px - ax) * dx + (py - ay) * dy) / length));
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}

/** Whether the point (m) lies within `width / 2` of the road's line: the importer's rule. */
export function covers(road: RoadDef, x: number, y: number): boolean {
  const half = road.width / 2;
  for (let i = 1; i < road.points.length; i++) {
    const a = road.points[i - 1];
    const b = road.points[i];
    if (a && b && distance(x, y, a.x, a.y, b.x, b.y) <= half) return true;
  }
  return false;
}

/** Per cell (row by row), whether a road's line covers its center. */
export function roadCover(map: MapDef): boolean[] {
  const roads = map.roads ?? [];
  const { width, height, cellSize } = map;
  const cells = new Array<boolean>(width * height).fill(false);
  if (roads.length === 0) return cells;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const cx = (x + 0.5) * cellSize;
      const cy = (y + 0.5) * cellSize;
      cells[y * width + x] = roads.some((r) => covers(r, cx, cy));
    }
  }
  return cells;
}

/** A road's line as an SVG path in cell units (`M1 2L3 4…`). */
export function roadPath(road: RoadDef, cellSize: number): string {
  return road.points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x / cellSize} ${p.y / cellSize}`).join('');
}
