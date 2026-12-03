import type { SightGridInfo } from '../bridge/protocol';
import { fogVisible } from '../bridge/snapshot';
import { FOG, FOG_ALPHA } from './palette';

/** Veil texels per sight cell along each axis (a 4 m cell → 1 m texels). */
export const TEXELS_PER_CELL = 4;
/** How far the sight grid's steps are smoothed away: the blur's standard deviation, m. */
const BLUR_M = 6;
/** How wide the veil's edge fades, m. */
const EDGE_M = 4;
/** Steps of the soft edge's color table. */
const LEVELS = 256;
/** How many cells either way a texel's upsampling filter reaches. */
const REACH = 2;
/** Catmull-Rom's undershoot and overshoot, as a share of its taps' range (2D, at most). */
const OVERSHOOT = 0.3;

/**
 * The fog's veil, drawn smooth. The sight grid's hidden cells (1) and seen cells (0) are
 * blurred, so its steps melt into curves; the blurred field is upsampled to texels with a
 * Catmull-Rom filter, and the veil fades in around its half-way contour. A seen patch much
 * smaller than the blur fades out of the veil. The fog itself is unchanged: this is how it
 * looks, not what is seen.
 *
 * Most of the map is all seen or all hidden; each step skips what is the same all around
 * (`sameAround`, from a summed-area table of the hidden cells).
 */
export class FogVeil {
  readonly width: number;
  readonly height: number;
  /** Premultiplied RGBA, `width` × `height`. */
  readonly pixels: Uint8Array;
  private readonly hidden: Float32Array;
  /** Hidden cells above and left of each grid corner: `(width + 1) × (height + 1)`. */
  private readonly sums: Int32Array;
  private readonly across: Float32Array;
  private readonly field: Float32Array;
  private readonly rows: Float32Array;
  /** Per cell: the field's lowest and highest value within REACH. */
  private readonly low: Float32Array;
  private readonly high: Float32Array;
  private readonly texels: Uint32Array;
  private readonly kernel: Float32Array;
  private readonly radius: number;
  private readonly taps: Taps;
  private readonly shades: Uint32Array;
  /** The soft edge's range of the field: veiled from `from` (clear) to `to` (fully). */
  private readonly from: number;
  private readonly to: number;

  constructor(private readonly grid: SightGridInfo) {
    const cells = grid.width * grid.height;
    this.width = grid.width * TEXELS_PER_CELL;
    this.height = grid.height * TEXELS_PER_CELL;
    this.pixels = new Uint8Array(this.width * this.height * 4);
    this.hidden = new Float32Array(cells);
    this.sums = new Int32Array((grid.width + 1) * (grid.height + 1));
    this.across = new Float32Array(cells);
    this.field = new Float32Array(cells);
    this.rows = new Float32Array(grid.height * this.width);
    this.low = new Float32Array(cells);
    this.high = new Float32Array(cells);
    this.texels = new Uint32Array(this.pixels.buffer);
    const sigma = BLUR_M / grid.cellSize;
    this.kernel = gaussian(sigma);
    this.radius = (this.kernel.length - 1) / 2;
    this.taps = taps(Math.max(this.width, this.height));
    this.shades = shades();
    // Across a straight edge the blurred field rises with slope 1 / (σ √(2π)) per cell.
    const half = EDGE_M / grid.cellSize / (sigma * Math.sqrt(2 * Math.PI)) / 2;
    this.from = 0.5 - half;
    this.to = 0.5 + half;
  }

  /** Repaints `pixels` from a fog bitset (one bit per sight cell, set where seen). */
  paint(fog: Uint32Array): void {
    this.readFog(fog);
    this.blur();
    this.findRanges();
    this.upsampleRows();
    this.upsampleColumns();
  }

  private readFog(fog: Uint32Array): void {
    const { width: gw, height: gh } = this.grid;
    const { hidden, sums } = this;
    for (let y = 0; y < gh; y++) {
      let row = 0;
      for (let x = 0; x < gw; x++) {
        const h = fogVisible(fog, gw, x, y) ? 0 : 1;
        hidden[y * gw + x] = h;
        row += h;
        sums[(y + 1) * (gw + 1) + x + 1] = sums[y * (gw + 1) + x + 1]! + row;
      }
    }
  }

  /**
   * The cell's hidden-ness (0 or 1) if every cell within `rx` across and `ry` down has it,
   * else -1. Cells past the border repeat it, so they never differ.
   */
  private sameAround(x: number, y: number, rx: number, ry: number): number {
    const { width: gw, height: gh } = this.grid;
    const x0 = Math.max(0, x - rx);
    const x1 = Math.min(gw, x + rx + 1);
    const y0 = Math.max(0, y - ry);
    const y1 = Math.min(gh, y + ry + 1);
    const s = this.sums;
    const n = s[y1 * (gw + 1) + x1]! - s[y0 * (gw + 1) + x1]! - s[y1 * (gw + 1) + x0]! + s[y0 * (gw + 1) + x0]!;
    return n === 0 ? 0 : n === (x1 - x0) * (y1 - y0) ? 1 : -1;
  }

  /** `hidden` → `field`, through a Gaussian (rows into `across`, then columns). */
  private blur(): void {
    const { width: gw, height: gh } = this.grid;
    const { hidden, across, field, kernel, radius } = this;
    for (let y = 0; y < gh; y++) {
      for (let x = 0; x < gw; x++) {
        const same = this.sameAround(x, y, radius, 0);
        if (same >= 0) {
          across[y * gw + x] = same;
          continue;
        }
        let sum = 0;
        for (let d = -radius; d <= radius; d++) sum += hidden[y * gw + clamp(x + d, gw)]! * kernel[d + radius]!;
        across[y * gw + x] = sum;
      }
    }
    for (let y = 0; y < gh; y++) {
      for (let x = 0; x < gw; x++) {
        const same = this.sameAround(x, y, radius, radius);
        if (same >= 0) {
          field[y * gw + x] = same;
          continue;
        }
        let sum = 0;
        for (let d = -radius; d <= radius; d++) sum += across[clamp(y + d, gh) * gw + x]! * kernel[d + radius]!;
        field[y * gw + x] = sum;
      }
    }
  }

  private findRanges(): void {
    const { width: gw, height: gh } = this.grid;
    const { field, low, high, radius } = this;
    for (let y = 0; y < gh; y++) {
      for (let x = 0; x < gw; x++) {
        const same = this.sameAround(x, y, radius + REACH, radius + REACH);
        let lo = same;
        let hi = same;
        if (same < 0) {
          lo = Infinity;
          hi = -Infinity;
          for (let dy = -REACH; dy <= REACH; dy++) {
            const row = clamp(y + dy, gh) * gw;
            for (let dx = -REACH; dx <= REACH; dx++) {
              const value = field[row + clamp(x + dx, gw)]!;
              if (value < lo) lo = value;
              if (value > hi) hi = value;
            }
          }
        }
        low[y * gw + x] = lo;
        high[y * gw + x] = hi;
      }
    }
  }

  /** Each cell row of the field at texel columns, into `rows`. */
  private upsampleRows(): void {
    const { width: gw, height: gh } = this.grid;
    const { width, field, rows, radius } = this;
    const { first, weights } = this.taps;
    for (let y = 0; y < gh; y++) {
      const row = y * gw;
      for (let x = 0; x < gw; x++) {
        const out = y * width + x * TEXELS_PER_CELL;
        const same = this.sameAround(x, y, radius + REACH, radius);
        if (same >= 0) {
          for (let k = 0; k < TEXELS_PER_CELL; k++) rows[out + k] = same;
          continue;
        }
        for (let k = 0; k < TEXELS_PER_CELL; k++) {
          const u = x * TEXELS_PER_CELL + k;
          const i = first[u]!;
          let sum = 0;
          for (let t = 0; t < 4; t++) sum += field[row + clamp(i + t, gw)]! * weights[4 * u + t]!;
          rows[out + k] = sum;
        }
      }
    }
  }

  /** Texel rows from `rows`, through the soft edge into colors. */
  private upsampleColumns(): void {
    const { width: gw, height: gh } = this.grid;
    const { width, height, rows, low, high, texels, shades, from, to } = this;
    const { first, weights } = this.taps;
    const step = LEVELS / (to - from);
    for (let v = 0; v < height; v++) {
      const cells = Math.floor(v / TEXELS_PER_CELL) * gw;
      const j = first[v]!;
      const y0 = clamp(j, gh) * width;
      const y1 = clamp(j + 1, gh) * width;
      const y2 = clamp(j + 2, gh) * width;
      const y3 = clamp(j + 3, gh) * width;
      const w0 = weights[4 * v]!;
      const w1 = weights[4 * v + 1]!;
      const w2 = weights[4 * v + 2]!;
      const w3 = weights[4 * v + 3]!;
      for (let x = 0; x < gw; x++) {
        const out = v * width + x * TEXELS_PER_CELL;
        // Where all of a cell's taps lie on one side of the soft edge, so do its texels.
        const spill = OVERSHOOT * (high[cells + x]! - low[cells + x]!);
        const clear = high[cells + x]! + spill <= from;
        if (clear || low[cells + x]! - spill >= to) {
          const shade = shades[clear ? 0 : LEVELS]!;
          for (let k = 0; k < TEXELS_PER_CELL; k++) texels[out + k] = shade;
          continue;
        }
        for (let k = 0; k < TEXELS_PER_CELL; k++) {
          const u = x * TEXELS_PER_CELL + k;
          const value = rows[y0 + u]! * w0 + rows[y1 + u]! * w1 + rows[y2 + u]! * w2 + rows[y3 + u]! * w3;
          const level = (value - from) * step;
          texels[out + k] = shades[level <= 0 ? 0 : level >= LEVELS ? LEVELS : Math.round(level)]!;
        }
      }
    }
  }
}

/** A normalized Gaussian, out to three standard deviations either way. */
function gaussian(sigma: number): Float32Array {
  const radius = Math.max(1, Math.ceil(3 * sigma));
  const kernel = new Float32Array(2 * radius + 1);
  let sum = 0;
  for (let d = -radius; d <= radius; d++) sum += kernel[d + radius] = Math.exp(-(d * d) / (2 * sigma * sigma));
  for (let i = 0; i < kernel.length; i++) kernel[i]! /= sum;
  return kernel;
}

/** The veil's premultiplied RGBA, as one word, for each level across the soft edge. */
function shades(): Uint32Array {
  const bytes = new Uint8Array((LEVELS + 1) * 4);
  const color = [(FOG >> 16) & 0xff, (FOG >> 8) & 0xff, FOG & 0xff, 255];
  for (let level = 0; level <= LEVELS; level++) {
    const alpha = smoothstep(level / LEVELS) * FOG_ALPHA;
    for (let c = 0; c < 4; c++) bytes[4 * level + c] = Math.round(color[c]! * alpha);
  }
  return new Uint32Array(bytes.buffer);
}

/** For each texel along an axis: its first of four cell taps, and their weights. */
interface Taps {
  first: Int32Array;
  weights: Float32Array;
}

function taps(length: number): Taps {
  const first = new Int32Array(length);
  const weights = new Float32Array(length * 4);
  for (let t = 0; t < length; t++) {
    // The texel's center in cell coordinates, where cell i's center is at i.
    const at = (t + 0.5) / TEXELS_PER_CELL - 0.5;
    const i = Math.floor(at);
    const f = at - i;
    const f2 = f * f;
    const f3 = f2 * f;
    first[t] = i - 1;
    weights[4 * t] = (-f3 + 2 * f2 - f) / 2;
    weights[4 * t + 1] = (3 * f3 - 5 * f2 + 2) / 2;
    weights[4 * t + 2] = (-3 * f3 + 4 * f2 + f) / 2;
    weights[4 * t + 3] = (f3 - f2) / 2;
  }
  return { first, weights };
}

function clamp(i: number, length: number): number {
  return i < 0 ? 0 : i >= length ? length - 1 : i;
}

function smoothstep(t: number): number {
  return t * t * (3 - 2 * t);
}
