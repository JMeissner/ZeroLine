// The radio line when the player's side first tracks an enemy strike's aircraft (plan M19):
// `Bomber inbound from the east`, the way being where it was spotted, seen from the middle of
// the map (its heading would mislead: a plane turning onto its run can point anywhere).
import type { Grid } from '../bridge/mapGrid';
import type { Catalog, MapDef, Vec2 } from '../bridge/protocol';
import { sectorAt } from './strikeText';

/** The eight ways, clockwise from east, as the map is drawn (+y south). */
const WAYS = ['east', 'southeast', 'south', 'southwest', 'west', 'northwest', 'north', 'northeast'] as const;

/** Which way `at` lies from `middle`; straight overhead, the way `heading` (rad) comes from. */
export function comesFrom(at: Vec2, middle: Vec2, heading: number): (typeof WAYS)[number] {
  const [dx, dy] = [at.x - middle.x, at.y - middle.y];
  const bearing = Math.hypot(dx, dy) < 1 ? Math.atan2(-Math.sin(heading), -Math.cos(heading)) : Math.atan2(dy, dx);
  const i = Math.round(bearing / (Math.PI / 4));
  return WAYS[((i % 8) + 8) % 8]!;
}

/** The radio line when a squad comes out of the air onto the ground at `at` (plan M22):
 * `Assault squad landed at Old town`. */
export function landedText(unit: number, at: Vec2, catalog: Catalog, map: MapDef, sectors: Grid<number>): string {
  return `${catalog.units[unit]?.name ?? 'Squad'} landed ${near(at, map, sectors)}`;
}

/** The radio line when a helicopter finds nobody at its pickup: `Nobody to pick up at Old
 * town: the helicopter turns back`. */
export function liftMissedText(at: Vec2, map: MapDef, sectors: Grid<number>): string {
  return `Nobody to pick up ${near(at, map, sectors)}: the helicopter turns back`;
}

/** `at Old town`, by the sector under `at`. */
function near(at: Vec2, map: MapDef, sectors: Grid<number>): string {
  const sector = sectorAt(sectors, map.cellSize, at);
  return `at ${(sector !== undefined && map.sectors[sector]?.name) || 'the edge of the map'}`;
}

/** `Bomber inbound from the east` (`Recon drone inbound from the north`, …), for an aircraft
 * spotted at `at` on a map `size` m across. */
export function spottedText(aircraft: number, at: Vec2, heading: number, size: { width: number; height: number }, catalog: Catalog): string {
  const name = catalog.aircraft[aircraft]?.name ?? 'Aircraft';
  return `${name} inbound from the ${comesFrom(at, { x: size.width / 2, y: size.height / 2 }, heading)}`;
}
