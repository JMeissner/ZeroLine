// A dashed line cut into its dashes, as SVG's `stroke-dasharray` would draw it: Pixi strokes
// only solid lines. Pure, so it's tested without Pixi.
import type { Point } from '../../bridge/mapSource';

/**
 * The dashes of the line through `points` (closed: back to the first point), `pattern` being
 * meters on, meters off, …, starting with a dash at the first point and running on across
 * corners. An odd pattern repeats twice over, as in SVG; one that isn't a list of lengths
 * adding up to more than nothing gives the whole line as one dash.
 */
export function dashes(points: readonly Point[], closed: boolean, pattern: readonly number[]): Point[][] {
  const first = points[0];
  const line = closed && first ? [...points, first] : [...points];
  const steps = pattern.length % 2 === 1 ? [...pattern, ...pattern] : [...pattern];
  const total = steps.reduce((s, v) => s + v, 0);
  if (steps.length === 0 || steps.some((v) => !(v >= 0)) || !(total > 0) || !Number.isFinite(total)) return [line];

  const out: Point[][] = [];
  let step = 0;
  let left = steps[0] ?? 0;
  let current: Point[] = first ? [first] : [];
  const on = () => step % 2 === 0;
  /** Ends the current piece at `p` and starts the next one there. */
  const turn = (p: Point) => {
    if (on() && current.length > 1) out.push(current);
    current = [p];
    step = (step + 1) % steps.length;
    left = steps[step] ?? 0;
  };
  for (let i = 1; i < line.length; i++) {
    let a = line[i - 1] as Point;
    const b = line[i] as Point;
    let length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    while (length >= left) {
      const t = length === 0 ? 0 : left / length;
      const p: Point = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
      current.push(p);
      length -= left;
      a = p;
      turn(p);
      if (length === 0) break;
    }
    if (length > 0) {
      left -= length;
      current.push(b);
    }
  }
  if (on() && current.length > 1) out.push(current);
  return out;
}
