// Right button: a click puts a tool away, a drag only moves the camera. Pure.

/** A screen point, px. */
export type ScreenPoint = { x: number; y: number };

/** A right press that moved less than this far (px) before release was a click. */
export const CLICK_PX = 5;

/** Whether a right press at `down` and its release at `up` (px) were a click, not a pan. */
export function rightClicked(down: ScreenPoint | undefined, up: ScreenPoint): boolean {
  return down !== undefined && Math.hypot(up.x - down.x, up.y - down.y) < CLICK_PX;
}
