// What's under a click. Pure functions over the latest snapshot and the map.
import type { DestructibleDef, Vec2 } from '../bridge/protocol';
import type { SquadView } from '../bridge/snapshot';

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

/** The index of the bridge or building whose area contains `at`, if any. */
export function destructibleAt(destructibles: readonly DestructibleDef[], cellSize: number, at: Vec2): number | undefined {
  const cx = Math.floor(at.x / cellSize);
  const cy = Math.floor(at.y / cellSize);
  const i = destructibles.findIndex(({ area }) => cx >= area.x && cx < area.x + area.width && cy >= area.y && cy < area.y + area.height);
  return i < 0 ? undefined : i;
}
