// Where a tutorial card goes (plan M12, Step 6): beside its first hole, so it never covers
// it, on whichever side has room (right, left, below, above), kept on the screen. Pure.
import type { ScreenRect } from '../../state/store';

/** The card's size, px (its height is a guess the CSS keeps close to). */
export const CARD = { width: 340, height: 190 };
/** The gap between the hole and the card, and the screen's edge kept free, px. */
const GAP = 16;
const EDGE = 12;
/** Below the top bar. */
const TOP = 48;

export function cardPlace(holes: readonly ScreenRect[], screen: { width: number; height: number }): { x: number; y: number } {
  const clampX = (x: number) => Math.max(EDGE, Math.min(screen.width - CARD.width - EDGE, x));
  const clampY = (y: number) => Math.max(TOP, Math.min(screen.height - CARD.height - EDGE, y));
  const hole = holes[0];
  if (!hole) return { x: clampX((screen.width - CARD.width) / 2), y: clampY(screen.height * 0.3) };
  const free = (x: number, y: number) => !holes.some((h) => x < h.x + h.width && x + CARD.width > h.x && y < h.y + h.height && y + CARD.height > h.y);
  const middleY = clampY(hole.y + hole.height / 2 - CARD.height / 2);
  const middleX = clampX(hole.x + hole.width / 2 - CARD.width / 2);
  const tries = [
    { x: hole.x + hole.width + GAP, y: middleY, fits: hole.x + hole.width + GAP + CARD.width <= screen.width - EDGE },
    { x: hole.x - GAP - CARD.width, y: middleY, fits: hole.x - GAP - CARD.width >= EDGE },
    { x: middleX, y: hole.y + hole.height + GAP, fits: hole.y + hole.height + GAP + CARD.height <= screen.height - EDGE },
    { x: middleX, y: hole.y - GAP - CARD.height, fits: hole.y - GAP - CARD.height >= TOP },
  ];
  const best = tries.find((t) => t.fits && free(t.x, t.y)) ?? tries.find((t) => t.fits);
  if (best) return { x: clampX(best.x), y: clampY(best.y) };
  return { x: clampX(screen.width - CARD.width - EDGE), y: clampY(screen.height - CARD.height - EDGE) };
}
