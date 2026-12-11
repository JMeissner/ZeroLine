// What's under a click. Pure functions over the latest snapshot and the map.
import { lineCells } from '../bridge/lines';
import type { DestructibleDef, Vec2 } from '../bridge/protocol';
import type { SquadView, StructureView, ZoneView } from '../bridge/snapshot';
import { areaContains, cellOf } from './geometry';

/** How close (m) a click must be to a squad's centroid to pick it. */
export const PICK_RADIUS_M = 12;

/** The squad whose centroid is nearest to `at`, if one is within `radius`. */
export function nearestSquad(squads: readonly SquadView[], at: Vec2, radius = PICK_RADIUS_M): SquadView | undefined {
  let best: SquadView | undefined;
  let bestDistance = radius * radius;
  for (const squad of squads) {
    const dx = squad.centroid.x - at.x;
    const dy = squad.centroid.y - at.y;
    const distance = dx * dx + dy * dy;
    if (distance <= bestDistance) {
      best = squad;
      bestDistance = distance;
    }
  }
  return best;
}

/** The squads whose centroids lie in the rectangle with corners `a` and `b`, either way round. */
export function squadsIn(squads: readonly SquadView[], a: Vec2, b: Vec2): SquadView[] {
  const [x0, x1] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
  const [y0, y1] = [Math.min(a.y, b.y), Math.max(a.y, b.y)];
  return squads.filter(({ centroid: c }) => c.x >= x0 && c.x <= x1 && c.y >= y0 && c.y <= y1);
}

/** The index of the bridge or building whose area contains `at`, if any. */
export function destructibleAt(destructibles: readonly DestructibleDef[], cellSize: number, at: Vec2): number | undefined {
  const cx = Math.floor(at.x / cellSize);
  const cy = Math.floor(at.y / cellSize);
  const i = destructibles.findIndex(({ area }) => cx >= area.x && cx < area.x + area.width && cy >= area.y && cy < area.y + area.height);
  return i < 0 ? undefined : i;
}

/** The zone under `at` (the latest drawn, if they overlap). */
export function zoneAt(zones: readonly ZoneView[], cellSize: number, at: Vec2): ZoneView | undefined {
  const cell = cellOf(at, cellSize);
  for (let i = zones.length - 1; i >= 0; i--) {
    const zone = zones[i];
    if (zone && areaContains(zone.area, cell)) return zone;
  }
  return undefined;
}

/** The structure under `at`: on a cell of a line's piece, or in a fixed shape's area. */
export function structureAt(structures: readonly StructureView[], cellSize: number, at: Vec2): StructureView | undefined {
  const cell = cellOf(at, cellSize);
  return structures.find((s) => {
    if (!areaContains(s.area, cell)) return false;
    if (s.shape.kind !== 'line') return true;
    return lineCells(s.shape.from, s.shape.to)
      .slice(s.shape.first, s.shape.last + 1)
      .some((c) => c.x === cell.x && c.y === cell.y);
  });
}
