// The pure parts of the intel marks: where the arrow ends (the target sector's cell nearest
// the staging point), the assembly area's dashed outline, a chevron head, dashes that flow
// along a line, how an attack's line fades, a report's pop, and the pointer at the view's
// edge toward a staging point off screen. Also the broad arrow polygon other marks use. No
// Pixi here.
import type { Grid } from '../bridge/mapGrid';
import type { Rect } from './camera';

export type Point = { x: number; y: number };

/** The center of the cell of `sector` nearest `from` (m), or undefined if it has none. */
export function nearestCellOf(grid: Grid<number>, sector: number, from: Point, cellSize: number): Point | undefined {
  let best: Point | undefined;
  let bestD = Infinity;
  const { width, height, cells } = grid;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (cells[y * width + x] !== sector) continue;
      const p = { x: (x + 0.5) * cellSize, y: (y + 0.5) * cellSize };
      const d = (p.x - from.x) ** 2 + (p.y - from.y) ** 2;
      if (d < bestD) {
        bestD = d;
        best = p;
      }
    }
  }
  return best;
}

/** The unit vector from `a` to `b` and the distance (a zero vector for the same point). */
function direction(a: Point, b: Point): { dx: number; dy: number; length: number } {
  const length = Math.hypot(b.x - a.x, b.y - a.y);
  return length === 0 ? { dx: 0, dy: 0, length } : { dx: (b.x - a.x) / length, dy: (b.y - a.y) / length, length };
}

/** A broad arrow from `from` to `to` (its tip): a shaft `width` wide and a head `head` long
 * and twice the shaft's width, as a flat polygon `[x0, y0, x1, y1, …]`. A head longer than
 * the arrow becomes the whole arrow. */
export function arrowPolygon(from: Point, to: Point, width: number, head: number): number[] {
  const { dx, dy, length } = direction(from, to);
  const h = Math.min(head, length);
  const nx = -dy;
  const ny = dx;
  const neck = { x: to.x - dx * h, y: to.y - dy * h };
  const w = width / 2;
  return [
    from.x + nx * w,
    from.y + ny * w,
    neck.x + nx * w,
    neck.y + ny * w,
    neck.x + nx * width,
    neck.y + ny * width,
    to.x,
    to.y,
    neck.x - nx * width,
    neck.y - ny * width,
    neck.x - nx * w,
    neck.y - ny * w,
    from.x - nx * w,
    from.y - ny * w,
  ];
}

/** The dashes of the line from `from` to `to`: pieces `dash` long with `gap` between, the
 * pattern shifted `offset` toward `to` (the first starting at `from` with none), cut at both
 * ends. */
export function dashes(from: Point, to: Point, dash: number, gap: number, offset = 0): [Point, Point][] {
  const { dx, dy, length } = direction(from, to);
  const out: [Point, Point][] = [];
  const period = dash + gap;
  if (dash <= 0 || period <= 0) return out;
  const phase = ((offset % period) + period) % period;
  for (let s = phase - period; s < length; s += period) {
    const a = Math.max(s, 0);
    const e = Math.min(s + dash, length);
    if (e <= a) continue;
    out.push([
      { x: from.x + dx * a, y: from.y + dy * a },
      { x: from.x + dx * e, y: from.y + dy * e },
    ]);
  }
  return out;
}

/** How far a dash pattern `period` long has flowed after `ms` at `speed` per second: the
 * `offset` for `dashes`, in [0, period). */
export function flow(ms: number, speed: number, period: number): number {
  if (period <= 0) return 0;
  const d = (ms / 1000) * speed;
  return ((d % period) + period) % period;
}

/** The unit vector from `a` toward `b` (east for the same point). */
export function heading(a: Point, b: Point): Point {
  const { dx, dy, length } = direction(a, b);
  return length === 0 ? { x: 1, y: 0 } : { x: dx, y: dy };
}

/**
 * The dashes of an assembly area's outline: an ellipse round `center` with semi-axes
 * `across` (perpendicular to `along`, the unit direction of its arrow) and `deep` (along
 * it), cut into `count` dashes each `fill` of its share. Each dash is a polyline.
 */
export function ellipseDashes(center: Point, along: Point, across: number, deep: number, count: number, fill = 0.6): Point[][] {
  const steps = 6;
  const out: Point[][] = [];
  for (let k = 0; k < count; k++) {
    const dash: Point[] = [];
    for (let i = 0; i <= steps; i++) {
      const t = ((k + (fill * i) / steps) / count) * 2 * Math.PI;
      const u = Math.cos(t) * across;
      const v = Math.sin(t) * deep;
      // `u` across the arrow (along its normal), `v` along it.
      dash.push({ x: center.x - along.y * u + along.x * v, y: center.y + along.x * u + along.y * v });
    }
    out.push(dash);
  }
  return out;
}

/** A chevron head at `tip`, pointing along the unit vector `along`, `size` long and as
 * wide: its two barbs and the notch between them, as a flat polygon `[left, tip, right,
 * notch]` (stroke `left → tip → right` for an open head). */
export function chevron(tip: Point, along: Point, size: number): number[] {
  const back = { x: tip.x - along.x * size, y: tip.y - along.y * size };
  const n = { x: -along.y * size * 0.5, y: along.x * size * 0.5 };
  const notch = { x: tip.x - along.x * size * 0.55, y: tip.y - along.y * size * 0.55 };
  return [back.x + n.x, back.y + n.y, tip.x, tip.y, back.x - n.x, back.y - n.y, notch.x, notch.y];
}

/** A new report's pop: the mark's scale `ms` after it, from `from` easing to 1 over
 * `duration`. */
export function pop(ms: number, duration: number, from: number): number {
  if (ms <= 0) return from;
  if (ms >= duration) return 1;
  const left = 1 - ms / duration;
  return 1 + (from - 1) * left * left;
}

/** Where to point at `target` from the edge of `view` when it's outside it: the nearest
 * point `margin` inside the view's edge, and the unit direction from there to it. Undefined
 * when `target` is in view. */
export function edgePointer(target: Point, view: Rect, margin: number): { at: Point; along: Point } | undefined {
  const inside = target.x >= view.x && target.x <= view.x + view.width && target.y >= view.y && target.y <= view.y + view.height;
  if (inside) return undefined;
  const clampTo = (v: number, lo: number, hi: number) => (lo > hi ? (lo + hi) / 2 : Math.min(hi, Math.max(lo, v)));
  const at = {
    x: clampTo(target.x, view.x + margin, view.x + view.width - margin),
    y: clampTo(target.y, view.y + margin, view.y + view.height - margin),
  };
  return { at, along: heading(at, target) };
}

/** How strongly an attack's arrow shows `ticks` after the attack went in: 1, fading to 0
 * over the last third of `fadeTicks` (it's news, not a plan any more). */
export function attackFade(ticks: number, fadeTicks: number): number {
  if (ticks <= 0) return 1;
  if (ticks >= fadeTicks) return 0;
  const start = (fadeTicks * 2) / 3;
  return ticks <= start ? 1 : 1 - (ticks - start) / (fadeTicks - start);
}

/** A slow pulse between `low` and 1, `period` ms long. */
export function pulse(now: number, period: number, low: number): number {
  return low + (1 - low) * (0.5 + 0.5 * Math.cos((2 * Math.PI * now) / period));
}
