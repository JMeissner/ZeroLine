// World meters → screen pixels through the camera's view, for HTML placed on the map. Pure.
import type { WorldRect } from '../state/store';

/** Where `point` (m) shows on a `screen` of this size (px) seen through `camera` (the view
 * in meters); undefined when it's off the screen. */
export function project(point: { x: number; y: number }, camera: WorldRect, screen: { width: number; height: number }): { x: number; y: number } | undefined {
  if (camera.width <= 0 || camera.height <= 0) return undefined;
  const x = ((point.x - camera.x) / camera.width) * screen.width;
  const y = ((point.y - camera.y) / camera.height) * screen.height;
  return x < 0 || y < 0 || x > screen.width || y > screen.height ? undefined : { x, y };
}
