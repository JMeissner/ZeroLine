// The enemy's approaches in prep (plan M11.1, Decision 9), from the mission's first wave
// and the map's entries: the roads it comes by, and whether armor is on them. For the
// arrows on the map (`render/ApproachLayer`) and the Intel panel (`prepIntelText.ts`).
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, MissionSetup } from '../bridge/protocol';
import { type Approach, nearestCellIn } from '../render/approach';

/** What the first wave needs to know of a unit (`units.json`). */
export type UnitFacts = { id: string; armor: number; squadSize: number };

/** One entry the first wave uses, in the order the setup names them. */
export type FirstWaveRoad = { entry: string; squads: number; vehicles: number; infantry: boolean; armor: boolean };

/** The entries the first wave comes by, with what comes on each. */
export function firstWaveRoads(setup: MissionSetup, units: readonly UnitFacts[]): FirstWaveRoad[] {
  const roads = new Map<string, FirstWaveRoad>();
  const byId = new Map(units.map((u) => [u.id, u]));
  for (const group of setup.attack?.waves?.[0]?.groups ?? []) {
    const unit = byId.get(group.unit);
    const road = roads.get(group.from) ?? { entry: group.from, squads: 0, vehicles: 0, infantry: false, armor: false };
    if (unit && unit.armor > 0) {
      road.vehicles += group.count * unit.squadSize;
      road.armor = true;
    } else {
      road.squads += group.count;
      road.infantry = true;
    }
    roads.set(group.from, road);
  }
  return [...roads.values()];
}

/** The arrows: from each first-wave entry toward the nearest cell of the defender's
 * starting ground. */
export function approaches(setup: MissionSetup, map: MapDef, sectors: Grid<number>, units: readonly UnitFacts[]): Approach[] {
  const ground = new Set(setup.territory[setup.player].flatMap((name) => {
    const i = map.sectors.findIndex((s) => s.name === name);
    return i < 0 ? [] : [i];
  }));
  return firstWaveRoads(setup, units).flatMap((road) => {
    const entry = map.entries.find((e) => e.name === road.entry);
    const to = entry && nearestCellIn(sectors, ground, entry.at, map.cellSize);
    return entry && to ? [{ entry: road.entry, from: entry.at, to, label: road.entry, armor: road.armor }] : [];
  });
}
