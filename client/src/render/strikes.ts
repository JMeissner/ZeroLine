// The pure parts of the strike layer: the warning's closing ring, a corridor's polygon, the
// dashes of an outline, and the arrow at a line's end. No Pixi here.
import type { Point } from './intel';

/** The closing ring's radius (m) with `firstInTicks` to go of a `warningTicks` warning: the
 * full `radius` at the cast, 0 at the first impact. */
export function closingRadius(radius: number, firstInTicks: number, warningTicks: number): number {
  if (warningTicks <= 0) return 0;
  return radius * Math.min(1, Math.max(0, firstInTicks / warningTicks));
}

/** A corridor `width` m wide from `from` to `to`, as a flat polygon `[x0, y0, …]` (four
 * corners); empty when the two ends are the same point. */
export function corridorPolygon(from: Point, to: Point, width: number): number[] {
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  if (length === 0) return [];
  const nx = (-(to.y - from.y) / length) * (width / 2);
  const ny = ((to.x - from.x) / length) * (width / 2);
  return [from.x + nx, from.y + ny, to.x + nx, to.y + ny, to.x - nx, to.y - ny, from.x - nx, from.y - ny];
}

/** How many straight pieces a wedge's curved edge is drawn with. */
const WEDGE_STEPS = 16;

/** A wedge `arc` degrees wide around the way from `center` to `toward`, `range` m deep: an
 * emplaced gun's field of fire, as a flat polygon `[x0, y0, …]` (the center, then its curved
 * edge from one side to the other). */
export function wedgePolygon(center: Point, toward: Point, arc: number, range: number): number[] {
  const facing = Math.atan2(toward.y - center.y, toward.x - center.x);
  const half = (Math.min(arc, 360) * Math.PI) / 360;
  const out = [center.x, center.y];
  for (let i = 0; i <= WEDGE_STEPS; i++) {
    const a = facing - half + (2 * half * i) / WEDGE_STEPS;
    out.push(center.x + Math.cos(a) * range, center.y + Math.sin(a) * range);
  }
  return out;
}

/** The arcs of a dashed circle: `[start, end]` angles (rad), `dashes` dashes with gaps as
 * long. */
export function dashedArcs(dashes: number): [number, number][] {
  const step = (2 * Math.PI) / dashes;
  return Array.from({ length: dashes }, (_, i) => [i * step, i * step + step / 2]);
}

/** The segments of a dashed polyline through `points` (closed when `closed`): dashes of
 * `dash` m with gaps of `gap` m. */
export function dashedPath(points: readonly Point[], dash: number, gap: number, closed: boolean): [Point, Point][] {
  const out: [Point, Point][] = [];
  const ends = closed ? [...points, points[0]] : points;
  let pos = 0;
  for (let i = 0; i + 1 < ends.length; i++) {
    const a = ends[i] as Point;
    const b = ends[i + 1] as Point;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    let t = 0;
    while (t < length) {
      const inDash = pos % (dash + gap) < dash;
      const left = inDash ? dash - (pos % (dash + gap)) : dash + gap - (pos % (dash + gap));
      const step = Math.min(left, length - t);
      if (inDash) {
        const p = { x: a.x + ((b.x - a.x) * t) / length, y: a.y + ((b.y - a.y) * t) / length };
        const q = { x: a.x + ((b.x - a.x) * (t + step)) / length, y: a.y + ((b.y - a.y) * (t + step)) / length };
        out.push([p, q]);
      }
      t += step;
      pos += step;
    }
  }
  return out;
}

/** The corners of a corridor polygon, as points. */
export function corners(polygon: readonly number[]): Point[] {
  const out: Point[] = [];
  for (let i = 0; i + 1 < polygon.length; i += 2) out.push({ x: polygon[i] as number, y: polygon[i + 1] as number });
  return out;
}
