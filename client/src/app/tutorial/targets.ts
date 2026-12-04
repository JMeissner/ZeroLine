// Where a tutorial card points (plan M12, Decision 9): a map target as a rectangle in world
// meters and on the screen, and the point the camera looks at when the card opens. UI
// anchors are measured in the DOM by `wire.ts`. Pure.
import type { Grid } from '../../bridge/mapGrid';
import type { MapDef, Vec2 } from '../../bridge/protocol';
import type { ScreenRect, WorldRect } from '../../state/store';
import type { TutorialFacts } from './facts';
import type { Target } from './script';

/** The margin around a point, the massing point and a squad, m. */
export const POINT_M = 30;
export const SQUAD_M = 20;

/** The map's sectors and each one's bounding box, in cells. */
export type TargetGround = { map: MapDef; boxes: WorldRect[] };

/** Each sector's bounding box, in cells, from the map's sector grid. */
export function sectorBoxes(sectors: Grid<number>, count: number): WorldRect[] {
  const box = Array.from({ length: count }, () => ({ x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity }));
  sectors.cells.forEach((s, i) => {
    const b = box[s];
    if (!b) return;
    const x = i % sectors.width;
    const y = Math.floor(i / sectors.width);
    b.x0 = Math.min(b.x0, x);
    b.y0 = Math.min(b.y0, y);
    b.x1 = Math.max(b.x1, x + 1);
    b.y1 = Math.max(b.y1, y + 1);
  });
  return box.map((b) => (b.x1 < b.x0 ? { x: 0, y: 0, width: 0, height: 0 } : { x: b.x0, y: b.y0, width: b.x1 - b.x0, height: b.y1 - b.y0 }));
}

/** The target's rectangle in world meters, within the map; none for a UI anchor or what
 * isn't there now (no gathering reported, no squad of the unit, nothing lost). */
export function worldRect(target: Target, facts: TutorialFacts | undefined, ground: TargetGround): WorldRect | undefined {
  const { map, boxes } = ground;
  const cells = (r: WorldRect | undefined) => r && { x: r.x * map.cellSize, y: r.y * map.cellSize, width: r.width * map.cellSize, height: r.height * map.cellSize };
  const around = (at: Vec2, m: number) => ({ x: at.x - m, y: at.y - m, width: 2 * m, height: 2 * m });
  let rect: WorldRect | undefined;
  switch (target.kind) {
    case 'ui':
      return undefined;
    case 'sectors':
      rect = union(target.sectors.flatMap((s) => cells(boxes[s]) ?? []));
      break;
    case 'destructible':
      rect = cells(map.destructibles[target.destructible]?.area);
      break;
    case 'point':
      rect = around(target.at, POINT_M);
      break;
    case 'squad': {
      const squad = facts?.squads.find((s) => (target.unit === undefined || s.unit === target.unit) && (target.status === undefined || s.status === target.status));
      rect = squad && around(squad.centroid, SQUAD_M);
      break;
    }
    case 'massing':
      rect = facts?.intel.kind === 'massing' ? around(facts.intel.at, POINT_M) : undefined;
      break;
    case 'lost':
      rect = facts?.lastLost === undefined ? undefined : cells(boxes[facts.lastLost]);
      break;
  }
  return rect && clip(rect, { x: 0, y: 0, width: map.width * map.cellSize, height: map.height * map.cellSize });
}

/** The target's rectangle on the screen (px), seen through `camera` (the view in meters)
 * on a battlefield at `viewport` (px); clipped to the viewport, none if it's off it. */
export function screenRect(
  target: Target,
  facts: TutorialFacts | undefined,
  ground: TargetGround,
  camera: WorldRect,
  viewport: ScreenRect,
): ScreenRect | undefined {
  const world = worldRect(target, facts, ground);
  if (!world || camera.width <= 0 || camera.height <= 0) return undefined;
  const sx = viewport.width / camera.width;
  const sy = viewport.height / camera.height;
  const rect = {
    x: viewport.x + (world.x - camera.x) * sx,
    y: viewport.y + (world.y - camera.y) * sy,
    width: world.width * sx,
    height: world.height * sy,
  };
  return clip(rect, viewport);
}

/** Where the camera looks when a card opens: the middle of its first map target. */
export function cameraFor(targets: readonly Target[], facts: TutorialFacts | undefined, ground: TargetGround): Vec2 | undefined {
  for (const target of targets) {
    const rect = worldRect(target, facts, ground);
    if (rect) return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
  }
  return undefined;
}

function union(rects: readonly WorldRect[]): WorldRect | undefined {
  if (rects.length === 0) return undefined;
  const x0 = Math.min(...rects.map((r) => r.x));
  const y0 = Math.min(...rects.map((r) => r.y));
  const x1 = Math.max(...rects.map((r) => r.x + r.width));
  const y1 = Math.max(...rects.map((r) => r.y + r.height));
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
}

function clip(r: WorldRect, bounds: WorldRect): WorldRect | undefined {
  const x0 = Math.max(r.x, bounds.x);
  const y0 = Math.max(r.y, bounds.y);
  const x1 = Math.min(r.x + r.width, bounds.x + bounds.width);
  const y1 = Math.min(r.y + r.height, bounds.y + bounds.height);
  return x1 > x0 && y1 > y0 ? { x: x0, y: y0, width: x1 - x0, height: y1 - y0 } : undefined;
}
