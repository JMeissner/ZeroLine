import { describe, expect, it } from 'vitest';
import {
  type Camera,
  clamp,
  EDGE_PX,
  fit,
  lookAt,
  movedMoreThan,
  viewRect,
  MAX_ZOOM,
  panBy,
  relativeZoom,
  screenToWorld,
  worldToScreen,
  zoomAt,
} from './camera';

const VIEW = { width: 800, height: 600 };
/** River town: 640 × 400 m. Fitted inside 48 px margins (704 × 504 px), width limits:
 * zoom 1.1, and 440 px of map height. */
const MAP = { width: 640, height: 400 };

const close = (a: number, b: number) => expect(a).toBeCloseTo(b, 6);

describe('the camera', () => {
  it('fit centers the map at the zoom where it just fits inside the margins', () => {
    const c = fit(VIEW, MAP);
    expect(c.center).toEqual({ x: 320, y: 200 });
    close(c.zoom, 1.1);
    const topLeft = worldToScreen(c, { x: 0, y: 0 }, VIEW);
    close(topLeft.x, EDGE_PX);
    close(topLeft.y, 80); // 160 px of spare height, split evenly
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
    expect(zoomAt(c, { x: 400, y: 300 }, 0.01, VIEW, MAP).zoom).toBe(c.zoom);
    expect(zoomAt(c, { x: 400, y: 300 }, 1000, VIEW, MAP).zoom).toBe(MAX_ZOOM);
  });

  it("panning goes a margin past the map's edge, and no further", () => {
    const c = { center: { x: 320, y: 200 }, zoom: 4 }; // the view shows 200 × 150 m; the margin is 12 m
    const far = panBy(c, { x: 100_000, y: -100_000 }, VIEW, MAP);
    // Dragged right and up as far as possible: the left and bottom map edges stop 48 px inside the view.
    expect(far.center).toEqual({ x: 88, y: 337 });
    const topLeft = worldToScreen(far, { x: 0, y: 0 }, VIEW);
    close(topLeft.x, EDGE_PX);
    const bottom = worldToScreen(far, { x: 0, y: 400 }, VIEW);
    close(bottom.y, VIEW.height - EDGE_PX);
  });

  it('keeps the margin in screen px at every zoom', () => {
    for (const zoom of [2, 6, 12]) {
      const far = panBy({ center: { x: 320, y: 200 }, zoom }, { x: 100_000, y: 0 }, VIEW, MAP);
      close(worldToScreen(far, { x: 0, y: 0 }, VIEW).x, EDGE_PX);
    }
  });

  it('centers the map along an axis where it is smaller than the view', () => {
    // At the fitted zoom the map is 440 px tall in a 600 px view: y stays centered.
    const c = clamp({ center: { x: 0, y: 0 }, zoom: 1.1 }, VIEW, MAP);
    close(c.center.x, 320);
    close(c.center.y, 200);
  });
});

describe('the camera’s view for the minimap', () => {
  it('is the viewport in meters', () => {
    expect(viewRect({ center: { x: 100, y: 50 }, zoom: 2 }, { width: 400, height: 200 })).toEqual({ x: 0, y: 0, width: 200, height: 100 });
  });

  it('is reported only after a move of more than a meter', () => {
    const a = { x: 0, y: 0, width: 200, height: 100 };
    expect(movedMoreThan(undefined, a, 1)).toBe(true);
    expect(movedMoreThan(a, { ...a, x: 0.9 }, 1)).toBe(false);
    expect(movedMoreThan(a, { x: 0.5, y: 0.5, width: 200, height: 100 }, 1)).toBe(false);
    expect(movedMoreThan(a, { x: 1.5, y: 0, width: 200, height: 100 }, 1)).toBe(true);
  });

  it('looks at a point, kept inside the map and its margins', () => {
    const viewport = { width: 400, height: 200 };
    const bounds = { width: 1000, height: 1000 };
    expect(lookAt({ center: { x: 500, y: 500 }, zoom: 2 }, { x: 300, y: 300 }, viewport, bounds).center).toEqual({ x: 300, y: 300 });
    // 24 m of margin at 2 px/m.
    expect(lookAt({ center: { x: 500, y: 500 }, zoom: 2 }, { x: 0, y: 0 }, viewport, bounds).center).toEqual({ x: 76, y: 26 });
  });
});
