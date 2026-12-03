// A new map, as `harness map new` makes it: one sector over all of it, an entry in the
// middle of its east edge, and the sector's rally point in its middle.
import type { Doc } from './doc';

export const CELL = 2;
/** The most cells a side (the simulation's limit). */
export const MAX_CELLS = 1024;

/** `my-map`: lowercase words joined by `-`, as a file name. */
export const FILE_NAME = /^[a-z0-9]+(-[a-z0-9]+)*$/;

/** Why a size can't be used, or `undefined`. */
export function sizeProblem(meters: number): string | undefined {
  if (!Number.isFinite(meters) || meters < CELL) return `at least ${CELL} m`;
  if (Math.abs(meters / CELL - Math.round(meters / CELL)) > 1e-9) return `a multiple of ${CELL} m`;
  if (meters / CELL > MAX_CELLS) return `at most ${MAX_CELLS * CELL} m`;
  return undefined;
}

/** `my-map` → `My map`. */
export function titleOf(file: string): string {
  const words = file.replaceAll('-', ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function newMap(title: string, width: number, height: number, elevation: number): Doc {
  // The centre of the cell in the middle of a side, so a point never sits on a cell edge.
  const middle = (meters: number) => (Math.floor(meters / CELL / 2) + 0.5) * CELL;
  return {
    format: 1,
    name: title,
    cellSize: CELL,
    size: { width, height },
    elevation,
    areas: [],
    hills: [],
    lines: [],
    roads: [],
    buildings: [],
    bridges: [],
    sectors: [{ id: 's1', name: 'Whole map', points: [[0, 0], [width, 0], [width, height], [0, height]] }],
    points: [
      { id: 'p1', kind: 'entry', name: 'East edge', at: [width - CELL / 2, middle(height)] },
      { id: 'p2', kind: 'rally', name: 'Centre', at: [middle(width), middle(height)] },
    ],
    approaches: [],
    labels: [],
  };
}
