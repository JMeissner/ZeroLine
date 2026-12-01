// The Intel panel in prep (plan M11.1, Decision 9): the first wave in words, from the same
// data as the approach arrows. The setup's own content, shown to the player who owns the
// mission. Later waves stay a surprise.
import type { MapDef, MissionSetup, Vec2 } from '../bridge/protocol';
import type { PrepIntel } from '../state/store';
import { firstWaveRoads, type UnitFacts } from './approaches';

type Compass = 'north' | 'east' | 'south' | 'west';

/** The map edge nearest `at`. */
function edgeOf(at: Vec2, width: number, height: number): Compass {
  const gaps: [Compass, number][] = [
    ['west', at.x],
    ['east', width - at.x],
    ['north', at.y],
    ['south', height - at.y],
  ];
  return gaps.reduce((a, b) => (b[1] < a[1] ? b : a))[0];
}

/** `30 squads and 4 armored vehicles`, `12 squads`, `2 armored vehicles`. */
function forceText(squads: number, vehicles: number): string {
  const parts: string[] = [];
  if (squads > 0) parts.push(`${squads} ${squads === 1 ? 'squad' : 'squads'}`);
  if (vehicles > 0) parts.push(`${vehicles} armored ${vehicles === 1 ? 'vehicle' : 'vehicles'}`);
  return parts.join(' and ');
}

/** The first wave: `First wave: 29 squads and 4 armored vehicles from the east.` and one row
 * per road; undefined for a mission without waves. */
export function prepIntel(setup: MissionSetup, map: MapDef, units: readonly UnitFacts[]): PrepIntel | undefined {
  const roads = firstWaveRoads(setup, units);
  if (roads.length === 0) return undefined;
  const width = map.width * map.cellSize;
  const height = map.height * map.cellSize;
  const sides = new Map<Compass, number>();
  for (const road of roads) {
    const entry = map.entries.find((e) => e.name === road.entry);
    if (entry) {
      const side = edgeOf(entry.at, width, height);
      sides.set(side, (sides.get(side) ?? 0) + 1);
    }
  }
  const side = [...sides.entries()].reduce<[Compass, number] | undefined>((a, b) => (!a || b[1] > a[1] ? b : a), undefined)?.[0];
  const squads = roads.reduce((n, r) => n + r.squads, 0);
  const vehicles = roads.reduce((n, r) => n + r.vehicles, 0);
  const from = side ? ` from the ${side}` : '';
  return {
    summary: `First wave: ${forceText(squads, vehicles)}${from}.`,
    roads: roads.map((r) => ({
      road: r.entry,
      what: r.infantry && r.armor ? 'Infantry and armor' : r.armor ? 'Armor' : 'Infantry',
      armor: r.armor,
    })),
  };
}
