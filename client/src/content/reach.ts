// How far a unit sees and fires, and how far an ability's building reaches, from the catalog:
// what the battlefield rings around a squad or a building, and around what the player is
// about to place.
import type { Catalog, Vec2 } from '../bridge/protocol';
import type { Side, StructureView } from '../bridge/snapshot';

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

/** How far a unit's weapon reaches into the air (plan M19), m of slant range: alone, and
 * while an own air search radar covers it (its own range if it has no cued one); and the
 * highest it reaches. None for a unit that doesn't fire at aircraft. */
export type AirReach = { range: number; cued: number; ceiling: number };

export function airReach(catalog: Catalog, unit: number): AirReach | undefined {
  const def = catalog.units[unit];
  const air = def && catalog.weapons[def.weapon]?.air;
  if (!air) return undefined;
  return { range: air.range, cued: Math.max(air.range, air.cued?.range ?? 0), ceiling: air.ceiling };
}

/** How far out from its middle an aircraft `altitude` m up is in reach, m on the ground;
 * none above its ceiling or beyond its slant range. */
export function groundReach(slant: number, ceiling: number, altitude: number): number | undefined {
  if (altitude > ceiling || slant <= altitude) return undefined;
  return Math.sqrt(slant * slant - altitude * altitude);
}

/** A standing air search radar: its middle and range, m. */
export type RadarCover = { at: Vec2; range: number };

/** `side`'s air search radars that stand (every cell built), among `structures`. */
export function radarsOf(structures: readonly StructureView[], catalog: Catalog, side: Side, cellSize: number): RadarCover[] {
  const out: RadarCover[] = [];
  for (const s of structures) {
    const range = catalog.structures[s.def]?.radar?.range;
    const { x, y, width, height } = s.area;
    if (range === undefined || s.side !== side || s.built < width * height) continue;
    out.push({ at: { x: (x + width / 2) * cellSize, y: (y + height / 2) * cellSize }, range });
  }
  return out;
}

/** Whether one of `radars` covers `at`. */
export function covered(radars: readonly RadarCover[], at: Vec2): boolean {
  return radars.some((r) => (r.at.x - at.x) ** 2 + (r.at.y - at.y) ** 2 <= r.range * r.range);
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
