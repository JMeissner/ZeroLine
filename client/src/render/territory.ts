// The pure parts of the territory picture: each sector's shape as row runs, the borders
// between each pair of sectors, which of them are the front line, how a sector is washed,
// and which markers stand at the rally points. No Pixi here.
import type { Grid } from '../bridge/mapGrid';
import { type SectorView, Side, type Viewer } from '../bridge/snapshot';
import { CAPTURE_ALPHA, CONTESTED_ALPHA, WASH_ALPHA } from './palette';

/** A line from (x0, y0) to (x1, y1), in cells. */
export type Segment = { x0: number; y0: number; x1: number; y1: number };

/** A run of cells along a row: `length` cells from (x, y). */
export type Run = { x: number; y: number; length: number };

/** For each sector index `0..count`, its cells as row runs, top to bottom. */
export function sectorRuns(sectors: Grid<number>, count: number): Run[][] {
  const runs: Run[][] = Array.from({ length: count }, () => []);
  const { width, height, cells } = sectors;
  for (let y = 0; y < height; y++) {
    let x = 0;
    while (x < width) {
      const s = cells[y * width + x] ?? -1;
      let end = x + 1;
      while (end < width && cells[y * width + end] === s) end++;
      runs[s]?.push({ x, y, length: end - x });
      x = end;
    }
  }
  return runs;
}

/** The border between sectors `a` and `b` (`a < b`), as merged segments in cells. */
export type Border = { a: number; b: number; segments: Segment[] };

/** Every border between two sectors, with runs along a row or column merged. In order of
 * `(a, b)`. */
export function borders(sectors: Grid<number>): Border[] {
  const { width, height, cells } = sectors;
  const at = (x: number, y: number) => cells[y * width + x] ?? -1;
  const byPair = new Map<string, Border>();
  const add = (p: number, q: number, segment: Segment) => {
    const [a, b] = p < q ? [p, q] : [q, p];
    const key = `${a}:${b}`;
    let border = byPair.get(key);
    if (!border) {
      border = { a, b, segments: [] };
      byPair.set(key, border);
    }
    border.segments.push(segment);
  };
  // Horizontal borders: between row y − 1 and row y; a run ends where the pair changes.
  for (let y = 1; y < height; y++) {
    let start = -1;
    let pair = '';
    for (let x = 0; x <= width; x++) {
      const up = x < width ? at(x, y - 1) : -1;
      const down = x < width ? at(x, y) : -1;
      const here = x < width && up !== down ? `${up}:${down}` : '';
      if (here !== pair) {
        if (pair) {
          const [p, q] = pair.split(':').map(Number) as [number, number];
          add(p, q, { x0: start, y0: y, x1: x, y1: y });
        }
        pair = here;
        start = x;
      }
    }
  }
  // Vertical borders: between column x − 1 and column x.
  for (let x = 1; x < width; x++) {
    let start = -1;
    let pair = '';
    for (let y = 0; y <= height; y++) {
      const left = y < height ? at(x - 1, y) : -1;
      const right = y < height ? at(x, y) : -1;
      const here = y < height && left !== right ? `${left}:${right}` : '';
      if (here !== pair) {
        if (pair) {
          const [p, q] = pair.split(':').map(Number) as [number, number];
          add(p, q, { x0: x, y0: start, x1: x, y1: y });
        }
        pair = here;
        start = y;
      }
    }
  }
  return [...byPair.values()].sort((m, n) => m.a - n.a || m.b - n.b);
}

/** The borders split into the front line (between sectors different sides hold) and the
 * rest. */
export function frontLine(all: readonly Border[], holders: readonly Side[]): { front: Border[]; quiet: Border[] } {
  const front: Border[] = [];
  const quiet: Border[] = [];
  for (const border of all) {
    (holders[border.a] !== holders[border.b] ? front : quiet).push(border);
  }
  return { front, quiet };
}

/** A sector's word as it changes the picture: whether it needs a redraw. */
export function sectorKey(s: SectorView): number {
  return s.holder | (Math.round(s.capture * 255) << 8) | (Number(s.contested) << 16) | (Number(s.supplied) << 17) | (Number(s.forward) << 18);
}

/** The side whose flags show: the viewer's, or the defender's (the player's) for `all`. */
export function flagSide(viewer: Viewer): Side {
  return viewer === 'all' ? Side.Defender : viewer;
}

/** What stands at a sector's rally point: the viewer's flag (dimmed when the sector is cut
 * off), and a chevron for the attacker's forward spawn point. */
export type Marker = { kind: 'flag'; side: Side; dim: boolean } | { kind: 'chevron' };

export function markers(sector: SectorView, viewer: Viewer): Marker[] {
  const out: Marker[] = [];
  const side = flagSide(viewer);
  if (sector.holder === side) out.push({ kind: 'flag', side, dim: !sector.supplied });
  if (sector.forward) out.push({ kind: 'chevron' });
  return out;
}

/** How much a wash pulses while contested: its alpha × this, at `ms`. */
export function contestedPulse(ms: number): number {
  return 0.7 + 0.3 * Math.sin((ms / 1000) * Math.PI);
}

/** A flash's strength `ms` after it started, over `durationMs`: 1 → 0. */
export function flashStrength(ms: number, durationMs: number): number {
  return ms < 0 || ms >= durationMs ? 0 : 1 - ms / durationMs;
}

/** A sector's wash alpha at `ms`: none on the viewer side's own ground (the defender's for
 * `all`, as for flags), the holder's wash elsewhere, pulsing while contested. */
export function washAlpha(sector: SectorView, viewer: Viewer, ms: number): number {
  if (sector.holder === flagSide(viewer)) return 0;
  return WASH_ALPHA * (sector.contested ? contestedPulse(ms) : 1);
}

/** The taker's progress over a sector at `ms`. On contested own ground it carries the
 * pulse, from at least `CONTESTED_ALPHA`, so a fight there reads before progress shows. */
export function captureAlpha(sector: SectorView, viewer: Viewer, ms: number): number {
  const alpha = sector.capture * CAPTURE_ALPHA;
  if (!sector.contested || sector.holder !== flagSide(viewer)) return alpha;
  return Math.max(alpha, CONTESTED_ALPHA) * contestedPulse(ms);
}
