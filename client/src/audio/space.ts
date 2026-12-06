// Where a sound sits for the listener: pan from its place across the screen, volume and a
// muffling filter from how far off the screen it is and how far the camera is zoomed out.
import type { Vec2 } from '../bridge/protocol';
import type { SpaceDef } from './bank';

/** The camera's view, in meters (the store's `WorldRect`). */
export type View = { x: number; y: number; width: number; height: number };

/** How a voice is placed: gain 0–1, pan −1 (left) to 1, low-pass cutoff (Hz). */
export type Placement = { gain: number; pan: number; cutoffHz: number };

/** Not in the world: straight to both ears. */
export function flat(space: SpaceDef): Placement {
  return { gain: 1, pan: 0, cutoffHz: space.clearHz };
}

/** How far the camera is zoomed out, 0 (close) to 1 (the far view or wider). */
export function zoomOut(view: View, space: SpaceDef): number {
  const span = Math.log(space.farView / space.nearView);
  return clamp(Math.log(Math.max(view.width, 1) / space.nearView) / span, 0, 1);
}

/** A sound at `at` (m) heard through `view`; without a view (no camera yet), flat. */
export function place(at: Vec2, view: View | undefined, space: SpaceDef): Placement {
  if (!view) return flat(space);
  const halfW = Math.max(view.width / 2, 1);
  const halfH = Math.max(view.height / 2, 1);
  const dx = (at.x - (view.x + halfW)) / halfW;
  const dy = (at.y - (view.y + halfH)) / halfH;
  // 1 at the screen's edge, beyond it offscreen.
  const r = Math.max(Math.abs(dx), Math.abs(dy));
  const beyond = Math.max(0, r - 1);
  const distanceGain = r <= 1 ? 1 - (1 - space.edgeGain) * r : Math.max(space.offscreenFloor, space.edgeGain * Math.exp(-beyond / space.offscreenFalloff));
  const zoom = zoomOut(view, space);
  const muffle = clamp(space.zoomMuffle * zoom + space.distanceMuffle * beyond, 0, 1);
  return {
    gain: distanceGain * (1 - space.zoomQuiet * zoom),
    pan: clamp(dx, -1, 1) * space.pan,
    cutoffHz: space.clearHz * Math.pow(space.muffledHz / space.clearHz, muffle),
  };
}

export function clamp(x: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, x));
}
