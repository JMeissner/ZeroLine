import { describe, expect, it } from 'vitest';
import {
  type Camera,
  clamp,
  fit,
  MAX_ZOOM,
  panBy,
  relativeZoom,
  screenToWorld,
  worldToScreen,
  zoomAt,
} from './camera';

const VIEW = { width: 800, height: 600 };
/** River town: 640 × 400 m. Fitted, width limits: zoom 1.25, and 500 px of map height. */
const MAP = { width: 640, height: 400 };

const close = (a: number, b: number) => expect(a).toBeCloseTo(b, 6);

describe('the camera', () => {
  it('fit centers the map at the zoom where it just fits', () => {
    const c = fit(VIEW, MAP);
    expect(c).toEqual({ center: { x: 320, y: 200 }, zoom: 1.25 });
    const topLeft = worldToScreen(c, { x: 0, y: 0 }, VIEW);
    close(topLeft.x, 0);
    close(topLeft.y, 50); // 100 px of spare height, split evenly
    expect(relativeZoom(c, VIEW, MAP)).toBe(1);
  });

  it('screenToWorld inverts worldToScreen', () => {
    const c: Camera = { center: { x: 123, y: 45 }, zoom: 3.7 };
    for (const p of [
      { x: 0, y: 0 },
      { x: 640, y: 400 },
      { x: 17.5, y: 300.25 },
    ]) {
      const back = screenToWorld(c, worldToScreen(c, p, VIEW), VIEW);
      close(back.x, p.x);
      close(back.y, p.y);
    }
  });

  it('zoomAt keeps the world point under the cursor fixed', () => {
    const c = { ...fit(VIEW, MAP), zoom: 4 };
    const cursor = { x: 500, y: 250 };
    const before = screenToWorld(c, cursor, VIEW);
    const zoomed = zoomAt(c, cursor, 1.5, VIEW, MAP);
    expect(zoomed.zoom).toBe(6);
    const after = screenToWorld(zoomed, cursor, VIEW);
    close(after.x, before.x);
    close(after.y, before.y);
  });

  it('zoom stays within its limits', () => {
    const c = fit(VIEW, MAP);
    expect(zoomAt(c, { x: 400, y: 300 }, 0.01, VIEW, MAP).zoom).toBe(1.25);
    expect(zoomAt(c, { x: 400, y: 300 }, 1000, VIEW, MAP).zoom).toBe(MAX_ZOOM);
  });

  it("panning can't push the map out of view", () => {
    const c = { center: { x: 320, y: 200 }, zoom: 4 }; // the view shows 200 × 150 m
    const far = panBy(c, { x: 100_000, y: -100_000 }, VIEW, MAP);
    // Dragged right and up as far as possible: the left and bottom map edges reach the view's edges.
    expect(far.center).toEqual({ x: 100, y: 325 });
    const topLeft = worldToScreen(far, { x: 0, y: 0 }, VIEW);
    close(topLeft.x, 0);
  });

  it('centers the map along an axis where it is smaller than the view', () => {
    // At the fitted zoom the map is 500 px tall in a 600 px view: y stays centered.
    const c = clamp({ center: { x: 0, y: 0 }, zoom: 1.25 }, VIEW, MAP);
    expect(c.center).toEqual({ x: 320, y: 200 });
  });
});
