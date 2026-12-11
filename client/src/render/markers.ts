// The silhouettes above infantry dots: their shapes (as polygons in a frame of the marker
// atlas) and where one sits on its dot. Pure, so it's tested without Pixi.
import type { Marker } from './unitLooks';

/** One atlas frame, px: every silhouette is drawn in a frame this size, centered. */
export const FRAME_W = 64;
export const FRAME_H = 28;
/** A marker is this many dot diameters wide and high (high enough that a barrel or a
 * bipod leg is still a pixel at mid zoom). */
const MARKER_WIDTH = 1.6;
const MARKER_HEIGHT = 0.7;
/** The gap between the dot's top and the marker's bottom, in dot diameters. */
const MARKER_GAP = 0.15;

export const MARKERS: readonly Marker[] = ['mg', 'launcher', 'smg', 'spade', 'scope', 'mortar', 'binoculars', 'manpad'];

/** Where a marker's center sits relative to its dot's center (`dy`, m; up is negative), and
 * its scale from atlas px to m, for a dot `dotMeters` across. */
export function markerPlacement(dotMeters: number): { dy: number; scale: number } {
  const height = MARKER_HEIGHT * dotMeters;
  return {
    dy: -(dotMeters / 2 + MARKER_GAP * dotMeters + height / 2),
    scale: (MARKER_WIDTH * dotMeters) / FRAME_W,
  };
}

/** Flat x, y lists, px in one frame. */
type Polygon = number[];

/** A rectangle as a polygon. */
function box(x0: number, y0: number, x1: number, y1: number): Polygon {
  return [x0, y0, x1, y0, x1, y1, x0, y1];
}

/** A bar of `width` from (x0, y0) to (x1, y1), as a polygon (a bipod leg). */
function bar(x0: number, y0: number, x1: number, y1: number, width: number): Polygon {
  const len = Math.hypot(x1 - x0, y1 - y0) || 1;
  const nx = (-(y1 - y0) / len) * (width / 2);
  const ny = ((x1 - x0) / len) * (width / 2);
  return [x0 + nx, y0 + ny, x1 + nx, y1 + ny, x1 - nx, y1 - ny, x0 - nx, y0 - ny];
}

/**
 * Each silhouette, side on, muzzle (or blade) to the right, as polygons filled together:
 * - **mg**: a long gun (stock, receiver, barrel) on a bipod of two short legs.
 * - **launcher**: a long, thick, straight tube with a small sight bump on top.
 * - **smg**: a short gun with a straight magazine pointing down (0.6 of the width).
 * - **spade**: a D-grip at the back, a thin handle, a broad blade (0.8 of the width).
 * - **scope**: a long, thin rifle with a telescope on top and no bipod.
 * - **mortar**: a thick tube standing steeply up to the right from its baseplate, held by a
 *   bipod (0.56 of the width).
 * - **binoculars**: two short barrels side by side, seen from the side as two stacked
 *   tubes joined by a hinge, wider at the eyepieces (0.5 of the width).
 * - **manpad**: a short, fat tube with a rounded seeker cap at its front, a grip under it
 *   and a sight on top (an AA missile).
 */
export function silhouette(marker: Marker): Polygon[] {
  switch (marker) {
    case 'mg':
      return [
        [0, 8, 12, 7, 12, 16, 2, 18], // stock
        box(12, 6, 32, 15), // receiver
        box(32, 8.5, 64, 12.5), // barrel
        bar(52, 11, 46, 27, 3.5), // bipod legs
        bar(52, 11, 58, 27, 3.5),
      ];
    case 'launcher':
      return [
        box(0, 10, 64, 21), // tube
        box(33, 4, 43, 10), // sight
      ];
    case 'smg':
      return [
        box(13, 8, 18, 17), // stub stock
        box(18, 7, 44, 15), // body
        box(44, 9.5, 51, 13), // barrel
        box(27.5, 15, 33, 27), // magazine
      ];
    case 'spade':
      return [
        // The D-grip: a ring, as its four sides.
        box(6.5, 6, 16, 9.5),
        box(6.5, 18.5, 16, 22),
        box(6.5, 6, 10, 22),
        box(12.5, 6, 16, 22),
        box(16, 12.5, 40, 15.5), // handle
        [40, 4, 52, 4, 57.5, 14, 52, 24, 40, 24], // blade
      ];
    case 'scope':
      return [
        [0, 13, 14, 12, 14, 20, 2, 24], // stock
        box(14, 12, 30, 17), // receiver
        box(30, 13.5, 64, 15.5), // barrel
        box(16, 5, 34, 9.5), // telescope
        box(22, 9.5, 26, 12), // its mount
      ];
    case 'mortar':
      return [
        box(14, 24, 32, 28), // baseplate
        bar(20, 23, 46, 5, 7), // tube
        box(46, 2, 50, 6), // its muzzle
        bar(36, 12, 32, 27, 3), // bipod legs
        bar(36, 12, 46, 27, 3),
      ];
    case 'binoculars':
      return [
        box(16, 3, 30, 12), // the near barrel's eyepiece half
        box(30, 4.5, 48, 12), // its objective
        box(16, 16, 30, 25), // the far barrel's eyepiece half
        box(30, 16, 48, 23.5), // its objective
        box(26, 12, 32, 16), // the hinge
      ];
    case 'manpad':
      return [
        box(4, 9, 52, 21), // tube
        [52, 9, 57, 10.5, 60, 15, 57, 19.5, 52, 21], // seeker cap
        box(20, 21, 26, 27), // grip
        box(16, 4, 28, 9), // sight
      ];
  }
}

/** The x extent of a silhouette, px (for the tests: each is centered in its frame). */
export function extent(marker: Marker): { min: number; max: number } {
  const xs = silhouette(marker).flatMap((p) => p.filter((_, i) => i % 2 === 0));
  return { min: Math.min(...xs), max: Math.max(...xs) };
}
