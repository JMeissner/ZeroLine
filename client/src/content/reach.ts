// How far a unit sees and fires, and how far an ability's building reaches, from the catalog:
// what the battlefield rings around a squad or a building, and around what the player is
// about to place.
import type { Catalog } from '../bridge/protocol';

/** A unit's reach, m: its sight; its weapon's range, and the range a lobbed weapon can't
 * fire within (0 for the rest); an emplaced gun's field of fire, degrees wide (none: all
 * round). */
export type UnitReach = { sight: number; range: number; minRange: number; arc: number | undefined };

export function unitReach(catalog: Catalog, unit: number): UnitReach | undefined {
  const def = catalog.units[unit];
  if (!def) return undefined;
  const weapon = catalog.weapons[def.weapon];
  return {
    sight: def.sight,
    range: weapon?.range ?? 0,
    minRange: weapon?.trajectory.kind === 'arc' ? weapon.trajectory.minRange : 0,
    arc: def.mobility.kind === 'emplaced' ? def.mobility.arc : undefined,
  };
}

/** How far the abilities cast from structure `def` reach from it, m (the farthest); none
 * when no ability is cast from it, or each reaches anywhere. */
export function structureReach(catalog: Catalog, def: number): number | undefined {
  let reach: number | undefined;
  for (const a of catalog.abilities) {
    const assets = a.assets;
    if (!assets?.structures.includes(def) || assets.reach.kind !== 'within') continue;
    reach = Math.max(reach ?? 0, assets.reach.range);
  }
  return reach;
}
