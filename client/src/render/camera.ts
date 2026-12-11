// The battlefield camera: pure math. View state, never game state; it produces no Command.
//
// `center` is in meters, `zoom` in screen px per meter. The view may go `EDGE_PX` past the
// map's edges, at any zoom, so the border never has to sit on the display's border. The
// smallest zoom shows the whole map with that margin; along an axis where the map and its
// margins are larger than the view they always cover the view, and along an axis where
// they're smaller the map is centered.

export type Point = { x: number; y: number };
export type Size = { width: number; height: number };
export type Camera = { center: Point; zoom: number };

/** The closest zoom: a 2 m cell is 24 px, a soldier's dot about 11 px. */
export const MAX_ZOOM = 12;

/** How far the view may go past each edge of the map, in screen px. */
export const EDGE_PX = 48;

/** The zoom at which the whole map just fits the viewport, with `EDGE_PX` on every side. */
export function fitZoom(viewport: Size, bounds: Size): number {
  const width = Math.max(1, viewport.width - 2 * EDGE_PX);
  const height = Math.max(1, viewport.height - 2 * EDGE_PX);
  return Math.max(1e-6, Math.min(width / bounds.width, height / bounds.height));
}

export function zoomLimits(viewport: Size, bounds: Size): { min: number; max: number } {
  const min = fitZoom(viewport, bounds);
  return { min, max: Math.max(MAX_ZOOM, min) };
}

/** The whole map, centered. */
export function fit(viewport: Size, bounds: Size): Camera {
  return { center: { x: bounds.width / 2, y: bounds.height / 2 }, zoom: fitZoom(viewport, bounds) };
}

/** The camera with its zoom inside the limits and the map with its margins covering (or
 * the map centered in) the view. */
export function clamp(camera: Camera, viewport: Size, bounds: Size): Camera {
  const { min, max } = zoomLimits(viewport, bounds);
  const zoom = Math.min(max, Math.max(min, camera.zoom));
  const pad = EDGE_PX / zoom;
  const axis = (center: number, view: number, extent: number) => {
    const half = view / (2 * zoom);
    return 2 * half >= extent + 2 * pad ? extent / 2 : Math.min(extent + pad - half, Math.max(half - pad, center));
  };
  return {
    zoom,
    center: {
      x: axis(camera.center.x, viewport.width, bounds.width),
      y: axis(camera.center.y, viewport.height, bounds.height),
    },
  };
}

export function worldToScreen(camera: Camera, p: Point, viewport: Size): Point {
  return {
    x: (p.x - camera.center.x) * camera.zoom + viewport.width / 2,
    y: (p.y - camera.center.y) * camera.zoom + viewport.height / 2,
  };
}

export function screenToWorld(camera: Camera, p: Point, viewport: Size): Point {
  return {
    x: (p.x - viewport.width / 2) / camera.zoom + camera.center.x,
    y: (p.y - viewport.height / 2) / camera.zoom + camera.center.y,
  };
}

/** Zooms by `factor`, keeping the world point under `screen` where it is (unless clamping
 * has to move the view, at the map's edges). */
export function zoomAt(camera: Camera, screen: Point, factor: number, viewport: Size, bounds: Size): Camera {
  const anchor = screenToWorld(camera, screen, viewport);
  const { min, max } = zoomLimits(viewport, bounds);
  const zoom = Math.min(max, Math.max(min, camera.zoom * factor));
  const center = {
    x: anchor.x - (screen.x - viewport.width / 2) / zoom,
    y: anchor.y - (screen.y - viewport.height / 2) / zoom,
  };
  return clamp({ center, zoom }, viewport, bounds);
}

/** Moves the view as if the map were dragged by `delta` screen px. */
export function panBy(camera: Camera, delta: Point, viewport: Size, bounds: Size): Camera {
  const center = { x: camera.center.x - delta.x / camera.zoom, y: camera.center.y - delta.y / camera.zoom };
  return clamp({ center, zoom: camera.zoom }, viewport, bounds);
}

/** The zoom relative to the fitted view: 1 when the whole map just fits. */
export function relativeZoom(camera: Camera, viewport: Size, bounds: Size): number {
  return camera.zoom / fitZoom(viewport, bounds);
}

/** A rectangle: the camera's view in meters, or a part of the screen in px. */
export type Rect = { x: number; y: number; width: number; height: number };

/** What the camera shows, in meters. */
export function viewRect(camera: Camera, viewport: Size): Rect {
  const width = viewport.width / camera.zoom;
  const height = viewport.height / camera.zoom;
  return { x: camera.center.x - width / 2, y: camera.center.y - height / 2, width, height };
}

/** Whether `b` differs from `a` by more than `by` in any edge (always, without `a`). */
export function movedMoreThan(a: Rect | undefined, b: Rect, by: number): boolean {
  if (!a) return true;
  return (
    Math.abs(a.x - b.x) > by ||
    Math.abs(a.y - b.y) > by ||
    Math.abs(a.x + a.width - (b.x + b.width)) > by ||
    Math.abs(a.y + a.height - (b.y + b.height)) > by
  );
}

/** The camera centered on `point`, kept inside the map and its margins. */
export function lookAt(camera: Camera, point: Point, viewport: Size, bounds: Size): Camera {
  return clamp({ center: point, zoom: camera.zoom }, viewport, bounds);
}
