// An air strike's plane on its way in (plan M15, Decision 8), shared by the aiming preview
// (tools/) and the flight (render/): from its side's air entry nearest the run's start
// straight to where it turns in, then along the run's line onto its start, and on along the
// run. Pure geometry, m.
import type { Vec2 } from './protocol';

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

/** The plane's way: `[entry, turn, from, to]`, the turn `lineUp` m before the run's start on
 * its line (none for a run with no heading). */
export function planePath(entry: Vec2, from: Vec2, to: Vec2, lineUp: number): Vec2[] {
  const d = Math.hypot(to.x - from.x, to.y - from.y);
  if (d < 1e-6) return [entry, from];
  const turn = { x: from.x - ((to.x - from.x) / d) * lineUp, y: from.y - ((to.y - from.y) / d) * lineUp };
  return [entry, turn, from, to];
}

/** The point `back` m before the end of `path`'s first `upTo` segments, walking back along
 * it (past its start, on along its first segment's line), and the heading there. */
export function backAlong(path: readonly Vec2[], upTo: number, back: number): { at: Vec2; heading: number } {
  let left = back;
  for (let i = Math.min(upTo, path.length - 1); i > 0; i--) {
    const a = path[i - 1]!;
    const b = path[i]!;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const heading = Math.atan2(b.y - a.y, b.x - a.x);
    if (left <= length || i === 1) {
      const t = length > 0 ? left / length : 0;
      return { at: { x: b.x - (b.x - a.x) * t, y: b.y - (b.y - a.y) * t }, heading };
    }
    left -= length;
  }
  const p = path[0] ?? { x: 0, y: 0 };
  return { at: p, heading: 0 };
}

/** How long `path`'s first `upTo` segments are, m. */
export function pathLength(path: readonly Vec2[], upTo = path.length - 1): number {
  let sum = 0;
  for (let i = 1; i <= Math.min(upTo, path.length - 1); i++) sum += Math.hypot(path[i]!.x - path[i - 1]!.x, path[i]!.y - path[i - 1]!.y);
  return sum;
}
