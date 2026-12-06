// The pure parts of the intel marks: where the push's arrow ends (the target sector's cell
// nearest the staging point), the open chevron, the massing mark's chevrons running inward
// and the gaps they leave in its ring, how an attack's arrow fades, a report's pop, and the
// pointer at the view's edge toward a staging point off screen. Also the broad arrow and the
// dashes other marks use. No Pixi here.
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

/** The unit vector from `a` toward `b` (east for the same point). */
export function heading(a: Point, b: Point): Point {
  const { dx, dy, length } = direction(a, b);
  return length === 0 ? { x: 1, y: 0 } : { x: dx, y: dy };
}

/** Every intel chevron's shape: its depth (arms' ends to tip) per width across its arms. */
export const VEE_DEPTH = 0.375;

/** An open chevron with its tip at `tip`, pointing along the unit vector `along`, `width`
 * across its arms' ends and `width × VEE_DEPTH` deep, as a flat polyline `[left, tip,
 * right]` to stroke. */
export function vee(tip: Point, along: Point, width: number): number[] {
  const depth = width * VEE_DEPTH;
  const bx = tip.x - along.x * depth;
  const by = tip.y - along.y * depth;
  const nx = (-along.y * width) / 2;
  const ny = (along.x * width) / 2;
  return [bx + nx, by + ny, tip.x, tip.y, bx - nx, by - ny];
}

/** How the massing mark's chevrons run: each travels from `from` to `to` ring radii from the
 * center over `period` ms, shrinking to `shrink` of its size, fading in over the first
 * `fadeIn` of its way and out over the last `fadeOut`; `count` of them on each side, evenly
 * spaced, so the next starts outside as one disappears. */
export type Conveyor = { period: number; count: number; from: number; to: number; shrink: number; fadeIn: number; fadeOut: number };

/** One chevron on its way in: its tip's distance from the center in ring radii, its size (1
 * as it enters) and how strongly it shows. */
export type Belt = { distance: number; scale: number; alpha: number };

/** The chevrons on one side of the massing mark `ms` into its loop. */
export function conveyor(ms: number, c: Conveyor): Belt[] {
  const out: Belt[] = [];
  for (let k = 0; k < c.count; k++) {
    const t = ms / c.period + k / c.count;
    const p = t - Math.floor(t);
    out.push({
      distance: c.from + (c.to - c.from) * p,
      scale: 1 + (c.shrink - 1) * p,
      alpha: Math.max(0, Math.min(1, p / c.fadeIn, (1 - p) / c.fadeOut)),
    });
  }
  return out;
}

/** Something crossing a ring: a segment, and how near the ring's line may come to it. */
export type Crossing = { a: Point; b: Point; clear: number };

/** What a chevron `vee(tip, along, width)` drawn `line` wide keeps clear of a ring it
 * crosses: its arms and its mitered tip, with `gap` between them and the ring. */
export function veeCrossings(tip: Point, along: Point, width: number, line: number, gap: number): Crossing[] {
  const [lx = 0, ly = 0, , , rx = 0, ry = 0] = vee(tip, along, width);
  // The miter reaches past the tip by half the line over the sine of the half angle.
  const miter = line / 2 / Math.sin(Math.atan(0.5 / VEE_DEPTH));
  const point = { x: tip.x + along.x * miter, y: tip.y + along.y * miter };
  const clear = line / 2 + gap;
  return [
    { a: { x: lx, y: ly }, b: tip, clear },
    { a: tip, b: { x: rx, y: ry }, clear },
    { a: tip, b: point, clear: gap },
  ];
}

/** The distance from `p` to the segment `a`–`b`. */
function toSegment(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / l2));
  return Math.hypot(p.x - a.x - t * dx, p.y - a.y - t * dy);
}

/**
 * The arcs of a ring round `center` (`radius` to its line's middle, `width` thick) that stay
 * clear of `crossings`: it's cut wherever its inside edge, middle or outside edge comes
 * nearer a crossing than its `clear`, so what crosses it shows through a gap. `[start, end]`
 * angles in radians, increasing, `end` possibly past 2π; the whole ring is `[[0, 2π]]`. A
 * piece shorter than the ring is thick (one between a chevron's arms) is left out, so it
 * doesn't read as a stray tick. The cuts fall on `steps` samples round the ring.
 */
export function ringArcs(center: Point, radius: number, width: number, crossings: readonly Crossing[], steps = 360): [number, number][] {
  const full = 2 * Math.PI;
  const angle = (i: number) => (i / steps) * full;
  const radii = [radius - width / 2, radius, radius + width / 2];
  const kept = Array.from({ length: steps }, (_, i) => {
    const a = angle(i);
    return radii.every((r) => {
      const p = { x: center.x + Math.cos(a) * r, y: center.y + Math.sin(a) * r };
      return crossings.every((c) => toSegment(p, c.a, c.b) >= c.clear);
    });
  });
  const first = kept.indexOf(false);
  if (first < 0) return [[0, full]];
  // From the first cut round to it again, so no arc is split at angle 0.
  const out: [number, number][] = [];
  let start: number | undefined;
  for (let i = first + 1; i <= first + steps; i++) {
    if (kept[i % steps]) start ??= i;
    else if (start !== undefined) {
      if ((angle(i - 1) - angle(start)) * radius >= width) out.push([angle(start), angle(i - 1)]);
      start = undefined;
    }
  }
  return out;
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
