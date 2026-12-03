// Plane geometry for the editor's tools, in meters: distances, hit tests, simplifying a
// freehand stroke, and cutting and joining sector outlines.
import type { Point } from '../doc/doc';

export function distance(a: Point, b: Point): number {
  return Math.hypot(a[0] - b[0], a[1] - b[1]);
}

/** The point of segment `ab` closest to `p`, and how far along it lies (0 at `a`, 1 at `b`). */
export function closestOnSegment(p: Point, a: Point, b: Point): { at: Point; t: number; distance: number } {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const length2 = dx * dx + dy * dy;
  const t = length2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2));
  const at: Point = [a[0] + t * dx, a[1] + t * dy];
  return { at, t, distance: distance(p, at) };
}

/** The closest point of a polyline (closed: back to its start) and the segment it's on. */
export function closestOnLine(p: Point, line: readonly Point[], closed: boolean): { at: Point; segment: number; distance: number } | undefined {
  let best: { at: Point; segment: number; distance: number } | undefined;
  const n = closed ? line.length : line.length - 1;
  for (let i = 0; i < n; i++) {
    const a = line[i];
    const b = line[(i + 1) % line.length];
    if (!a || !b) continue;
    const c = closestOnSegment(p, a, b);
    if (!best || c.distance < best.distance) best = { at: c.at, segment: i, distance: c.distance };
  }
  if (!best && line[0]) best = { at: line[0], segment: 0, distance: distance(p, line[0]) };
  return best;
}

/** Whether `p` lies inside the ring (even-odd rule). */
export function insideRing(p: Point, ring: readonly Point[]): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const a = ring[i];
    const b = ring[j];
    if (!a || !b) continue;
    if (a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) inside = !inside;
  }
  return inside;
}

/** The ring's area in m² (positive either way round). */
export function ringArea(ring: readonly Point[]): number {
  let twice = 0;
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i];
    const b = ring[(i + 1) % ring.length];
    if (a && b) twice += a[0] * b[1] - b[0] * a[1];
  }
  return Math.abs(twice) / 2;
}

/** A point well inside the ring: its vertices' mean if that's inside, else the middle of the
 * widest stretch of a horizontal line through the ring's middle. */
export function pointInside(ring: readonly Point[]): Point {
  const n = Math.max(1, ring.length);
  const mean: Point = [ring.reduce((s, p) => s + p[0], 0) / n, ring.reduce((s, p) => s + p[1], 0) / n];
  if (insideRing(mean, ring)) return mean;
  const y = mean[1];
  const xs: number[] = [];
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i];
    const b = ring[(i + 1) % ring.length];
    if (a && b && a[1] > y !== b[1] > y) xs.push(a[0] + ((y - a[1]) * (b[0] - a[0])) / (b[1] - a[1]));
  }
  xs.sort((p, q) => p - q);
  let best: Point = mean;
  let widest = -1;
  for (let i = 0; i + 1 < xs.length; i += 2) {
    const [x0, x1] = [xs[i] ?? 0, xs[i + 1] ?? 0];
    if (x1 - x0 > widest) {
      widest = x1 - x0;
      best = [(x0 + x1) / 2, y];
    }
  }
  return best;
}

/** Fewer points along the same stroke: none moves the line more than `tolerance` m
 * (Douglas–Peucker). */
export function simplify(points: readonly Point[], tolerance: number): Point[] {
  if (points.length <= 2) return [...points];
  const keep = new Array<boolean>(points.length).fill(false);
  keep[0] = true;
  keep[points.length - 1] = true;
  const stack: [number, number][] = [[0, points.length - 1]];
  while (stack.length > 0) {
    const [from, to] = stack.pop() ?? [0, 0];
    const a = points[from];
    const b = points[to];
    if (!a || !b) continue;
    let far = -1;
    let farthest = tolerance;
    for (let i = from + 1; i < to; i++) {
      const p = points[i];
      const d = p ? closestOnSegment(p, a, b).distance : 0;
      if (d > farthest) {
        farthest = d;
        far = i;
      }
    }
    if (far >= 0) {
      keep[far] = true;
      stack.push([from, far], [far, to]);
    }
  }
  return points.filter((_, i) => keep[i]);
}

/** Where segments `ab` and `cd` cross: the point, and how far along each (0–1). */
function crossing(a: Point, b: Point, c: Point, d: Point): { at: Point; t: number; u: number } | undefined {
  const r: Point = [b[0] - a[0], b[1] - a[1]];
  const s: Point = [d[0] - c[0], d[1] - c[1]];
  const denominator = r[0] * s[1] - r[1] * s[0];
  if (Math.abs(denominator) < 1e-12) return undefined;
  const t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / denominator;
  const u = ((c[0] - a[0]) * r[1] - (c[1] - a[1]) * r[0]) / denominator;
  if (t < 0 || t > 1 || u < 0 || u > 1) return undefined;
  return { at: [a[0] + t * r[0], a[1] + t * r[1]], t, u };
}

/** Cuts a ring in two along `cut`, a line that enters and leaves it (from its first crossing
 * of the outline to the next). The two pieces share the cut exactly, so together they cover
 * what the ring did. `undefined` when the line doesn't cross the outline twice. */
export function splitRing(ring: readonly Point[], cut: readonly Point[]): [Point[], Point[]] | undefined {
  type Hit = { at: Point; edge: number; along: number; step: number };
  const hits: Hit[] = [];
  for (let k = 0; k + 1 < cut.length; k++) {
    const c = cut[k];
    const d = cut[k + 1];
    if (!c || !d) continue;
    const found: Hit[] = [];
    for (let i = 0; i < ring.length; i++) {
      const a = ring[i];
      const b = ring[(i + 1) % ring.length];
      if (!a || !b) continue;
      const x = crossing(c, d, a, b);
      if (x) found.push({ at: x.at, edge: i, along: x.u, step: k + x.t });
    }
    hits.push(...found.sort((p, q) => p.step - q.step));
  }
  const [entry, exit] = hits;
  if (!entry || !exit || distance(entry.at, exit.at) < 1e-6) return undefined;
  // The cut's own points between the two crossings.
  const inner = cut.slice(Math.floor(entry.step) + 1, Math.floor(exit.step) + 1);
  const through = [entry.at, ...inner, exit.at];
  // The outline from just after one crossing round to just before the other.
  const walk = (from: Hit, to: Hit): Point[] => {
    const out: Point[] = [];
    if (from.edge === to.edge && from.along < to.along) return out;
    let i = (from.edge + 1) % ring.length;
    for (let n = 0; n < ring.length; n++) {
      const p = ring[i];
      if (p) out.push(p);
      if (i === to.edge) break;
      i = (i + 1) % ring.length;
    }
    return out;
  };
  const one = [...through, ...walk(exit, entry)];
  const other = [...[...through].reverse(), ...walk(entry, exit)];
  return [dedupe(one), dedupe(other)];
}

function same(a: Point, b: Point): boolean {
  return Math.abs(a[0] - b[0]) < 1e-6 && Math.abs(a[1] - b[1]) < 1e-6;
}

function dedupe(ring: Point[]): Point[] {
  const out = ring.filter((p, i) => {
    const previous = ring[i - 1];
    return !previous || !same(p, previous);
  });
  const first = out[0];
  const last = out.at(-1);
  if (out.length > 1 && first && last && same(first, last)) out.pop();
  return out;
}

/** Two rings that share a stretch of outline (the same points, run the other way round in
 * one of them), joined into one. `undefined` when they share no edge. */
export function mergeRings(a: readonly Point[], b: readonly Point[]): Point[] | undefined {
  const index = (ring: readonly Point[], p: Point) => ring.findIndex((q) => same(p, q));
  const n = a.length;
  // Shared points of a, in a's order.
  const shared = a.map((p) => index(b, p) >= 0);
  if (shared.filter(Boolean).length < 2) return undefined;
  // Find a's run of shared points (cyclically): start where a shared point follows an
  // unshared one.
  const start = shared.findIndex((s, i) => s && !shared[(i - 1 + n) % n]);
  if (start < 0) return undefined; // every point shared: the same ring
  let length = 0;
  while (length < n && shared[(start + length) % n]) length++;
  if (length < 2) return undefined;
  const first = a[start];
  const last = a[(start + length - 1) % n];
  if (!first || !last) return undefined;
  const bFirst = index(b, first);
  const bLast = index(b, last);
  // a runs first → last along the shared stretch; b runs last → first along it. Keep a from
  // last round to first (its own part), then b from first round to last (its own part).
  const out: Point[] = [];
  for (let i = 0; i <= n - length + 1; i++) {
    const p = a[(start + length - 1 + i) % n];
    if (p) out.push(p);
  }
  const m = b.length;
  const bSpan = (bLast - bFirst + m) % m;
  for (let i = 1; i < bSpan; i++) {
    const p = b[(bFirst + i) % m];
    if (p) out.push(p);
  }
  return dedupe(out);
}
