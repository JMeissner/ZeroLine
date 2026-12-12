// Aiming an airlift (plan M22): which of the player's squads is under the pointer and can
// ride. A hint, as everywhere in the tools: the sim decides, and says why when it refuses.
import type { CatalogUnit, SquadRef, Vec2 } from '../bridge/protocol';
import { sameRef, type SquadView } from '../bridge/snapshot';
import { nearestSquad } from './hitTest';
import type { ToolContext } from './Tool';

/** A body wider than this (radius, m) is a vehicle or a gun, not a soldier: the sim's. */
const VEHICLE_RADIUS_M = 1;

/** Whether a unit is soldiers on foot, who can ride in a helicopter. */
export function rides(unit: CatalogUnit | undefined): boolean {
  return unit !== undefined && unit.radius <= VEHICLE_RADIUS_M && unit.mobility.kind !== 'emplaced';
}

/** The player's squads that can ride. */
function riders(context: ToolContext): SquadView[] {
  return context.squads.filter((s) => s.side === context.player && rides(context.catalog.units[s.unit]));
}

/** The squad of the player's a click at `at` picks to be flown: zoomed out, the first on the
 * map symbol there that can ride; else the nearest. */
export function squadToLift(at: Vec2, context: ToolContext): SquadView | undefined {
  const own = riders(context);
  const symbol = context.symbols.find(({ box }) => at.x >= box.x && at.x < box.x + box.width && at.y >= box.y && at.y < box.y + box.height);
  for (const ref of symbol?.squads ?? []) {
    const squad = own.find((s) => sameRef(s.ref, ref));
    if (squad) return squad;
  }
  return nearestSquad(own, at);
}

/** The squad picked, as it is now (none if it's gone, or can't ride). */
export function pickedSquad(ref: SquadRef | undefined, context: ToolContext): SquadView | undefined {
  return ref && riders(context).find((s) => sameRef(s.ref, ref));
}
