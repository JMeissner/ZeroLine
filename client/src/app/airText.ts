// The radio line when the player's side first tracks an enemy strike's aircraft (plan M19):
// `Bomber inbound from the east`, the way being where it was spotted, seen from the middle of
// the map (its heading would mislead: a plane turning onto its run can point anywhere).
import type { Catalog, Vec2 } from '../bridge/protocol';

/** The eight ways, clockwise from east, as the map is drawn (+y south). */
const WAYS = ['east', 'southeast', 'south', 'southwest', 'west', 'northwest', 'north', 'northeast'] as const;

/** Which way `at` lies from `middle`; straight overhead, the way `heading` (rad) comes from. */
export function comesFrom(at: Vec2, middle: Vec2, heading: number): (typeof WAYS)[number] {
  const [dx, dy] = [at.x - middle.x, at.y - middle.y];
  const bearing = Math.hypot(dx, dy) < 1 ? Math.atan2(-Math.sin(heading), -Math.cos(heading)) : Math.atan2(dy, dx);
  const i = Math.round(bearing / (Math.PI / 4));
  return WAYS[((i % 8) + 8) % 8]!;
}

/** `Bomber inbound from the east` (`Recon drone inbound from the north`, …), for an aircraft
 * spotted at `at` on a map `size` m across. */
export function spottedText(aircraft: number, at: Vec2, heading: number, size: { width: number; height: number }, catalog: Catalog): string {
  const name = catalog.aircraft[aircraft]?.name ?? 'Aircraft';
  return `${name} inbound from the ${comesFrom(at, { x: size.width / 2, y: size.height / 2 }, heading)}`;
}
