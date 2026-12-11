// An air strike's plane on its way in (plan M15, Decision 8), shared by the aiming preview
// (tools/) and the flight (render/): from its side's air entry nearest the run's start
// straight to where its turn begins, round a circle onto the run's line, straight along it
// onto the run's start, and on along the run. The turn is a tangent arc, so the plane never
// changes heading at a point. Pure geometry, m.
import type { Vec2 } from './protocol';

/** How tight the plane turns onto its run, m. */
export const TURN_RADIUS_M = 70;
/** The turn is drawn with a point every this many radians. */
const TURN_STEP = Math.PI / 36;
/** A plane's heading is the way from this far behind it to this far ahead of it on its
 * path, m: so it turns smoothly through the turn's points. */
const HEADING_SPAN_M = 4;

/** The air entry nearest `at` (the first of equals), as the sim picks it; none without any. */
export function nearestEntry(entries: readonly Vec2[], at: Vec2): Vec2 | undefined {
  let best: Vec2 | undefined;
  let bestD = Infinity;
  for (const e of entries) {
    const d = (e.x - at.x) ** 2 + (e.y - at.y) ** 2;
    if (d < bestD) [best, bestD] = [e, d];
  }
  return best;
}

/**
 * The plane's way: `[entry, …turn…, lineUp point, from, to]`. It lines up on the run `lineUp`
 * m before the run's start; before that it turns onto the run's line round a circle of
 * `TURN_RADIUS_M`, which it joins along the tangent from the entry: the circle on the
 * entry's side, or where the entry is inside that one, the circle on the other side (it
 * crosses the line and swings round). The last two points are always the run's.
 */
export function planePath(entry: Vec2, from: Vec2, to: Vec2, lineUp: number): Vec2[] {
  const d = Math.hypot(to.x - from.x, to.y - from.y);
  if (d < 1e-6) return [entry, from];
  const u = { x: (to.x - from.x) / d, y: (to.y - from.y) / d };
  const lined = { x: from.x - u.x * lineUp, y: from.y - u.y * lineUp };
  // The entry, along the run (a) and across it (b), from where it lines up.
  const e = { x: entry.x - lined.x, y: entry.y - lined.y };
  const a = e.x * u.x + e.y * u.y;
  const left = { x: -u.y, y: u.x };
  const across = e.x * left.x + e.y * left.y;
  // The circle on the entry's side, turning left (counterclockwise) when it's on the left,
  // if the entry is outside it (a² + (b − r)² > r²); else the one on the other side.
  const r = TURN_RADIUS_M;
  const b = Math.abs(across);
  const near = a * a + b * b > 2 * b * r;
  if (Math.hypot(a, b) < 1e-6) return [entry, from, to];
  const turn = (across >= 0) === near ? 1 : -1;
  const n = { x: left.x * turn, y: left.y * turn };
  const c = { x: lined.x + n.x * r, y: lined.y + n.y * r };
  const dist = Math.hypot(entry.x - c.x, entry.y - c.y);
  const alpha = Math.atan2(entry.y - c.y, entry.x - c.x);
  const beta = Math.acos(Math.min(1, r / dist));
  // Where the tangent from the entry meets the circle, and where the plane leaves it.
  const join = alpha + turn * beta;
  const leave = Math.atan2(lined.y - c.y, lined.x - c.x);
  let sweep = turn * (leave - join);
  sweep = ((sweep % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  const steps = Math.max(1, Math.ceil(sweep / TURN_STEP));
  const out: Vec2[] = [entry];
  for (let i = 0; i < steps; i++) {
    const angle = join + (turn * sweep * i) / steps;
    out.push({ x: c.x + Math.cos(angle) * r, y: c.y + Math.sin(angle) * r });
  }
  out.push(lined, from, to);
  return out;
}

/** The point `distance` m along `path`'s first `upTo` segments (clamped to its ends; past
 * its end, on along its last segment's line). */
export function pointAlong(path: readonly Vec2[], distance: number, upTo = path.length - 1): Vec2 {
  const last = Math.min(upTo, path.length - 1);
  let left = distance;
  for (let i = 1; i <= last; i++) {
    const a = path[i - 1]!;
    const b = path[i]!;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    if (left <= length || i === last) {
      const t = length > 0 ? Math.max(0, left) / length : 0;
      return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
    }
    left -= length;
  }
  return path[0] ?? { x: 0, y: 0 };
}

/** Where the plane is `distance` m along `path` (as `pointAlong`), and its heading there:
 * the way through its path from a little behind to a little ahead, so it turns smoothly. */
export function poseAlong(path: readonly Vec2[], distance: number, upTo = path.length - 1): { at: Vec2; heading: number } {
  const at = pointAlong(path, distance, upTo);
  const back = pointAlong(path, distance - HEADING_SPAN_M, upTo);
  const ahead = pointAlong(path, distance + HEADING_SPAN_M, upTo);
  return { at, heading: Math.atan2(ahead.y - back.y, ahead.x - back.x) };
}

/** How long `path`'s first `upTo` segments are, m. */
export function pathLength(path: readonly Vec2[], upTo = path.length - 1): number {
  let sum = 0;
  for (let i = 1; i <= Math.min(upTo, path.length - 1); i++) sum += Math.hypot(path[i]!.x - path[i - 1]!.x, path[i]!.y - path[i - 1]!.y);
  return sum;
}

/** How far past a point target a plane's run is drawn, m (as the sim lays it). */
const POINT_RUN_M = 100;

/**
 * The way in from `entry` as the sim flies it: a plane onto its `run` (a line strike's), or
 * over a point target straight on from its entry; a missile (plan M20) straight onto the
 * point. `lineUp` is how far out a plane lines up on its run, m.
 */
export function wayIn(entry: Vec2, onto: { run: { from: Vec2; to: Vec2 } } | { point: Vec2 }, lineUp: number, missile: boolean): Vec2[] {
  if ('run' in onto) return planePath(entry, onto.run.from, onto.run.to, lineUp);
  const at = onto.point;
  if (missile) return [entry, at];
  const d = Math.hypot(at.x - entry.x, at.y - entry.y);
  const dir = d > 1e-6 ? { x: (at.x - entry.x) / d, y: (at.y - entry.y) / d } : { x: 1, y: 0 };
  return planePath(entry, at, { x: at.x + dir.x * POINT_RUN_M, y: at.y + dir.y * POINT_RUN_M }, lineUp);
}
