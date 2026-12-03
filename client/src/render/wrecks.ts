// The wrecks destroyed vehicles leave: where each died, which way it faced and whose it
// was, from the `killed` events. Pure, so it's tested without Pixi; WreckLayer draws them.
import type { CatalogUnit, TickEvents, Vec2 } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { lookOf } from './unitLooks';

export type Wreck = { at: Vec2; heading: number; side: Side; unit: number };

/** At most this many wrecks stay on the field; the oldest go first. */
export const MAX_WRECKS = 200;

/** Whether a dead soldier of catalog unit `unit` leaves a wreck (its look is a vehicle)
 * rather than a death mark. */
export function leavesWreck(units: readonly CatalogUnit[], unit: number): boolean {
  return lookOf(units[unit]?.id).kind === 'vehicle';
}

/** The wrecks the deaths in these steps leave, in order. */
export function wrecksOf(events: readonly TickEvents[], units: readonly CatalogUnit[]): Wreck[] {
  const out: Wreck[] = [];
  for (const step of events) {
    for (const e of step.events) {
      if (e.kind !== 'killed' || !leavesWreck(units, e.unit)) continue;
      out.push({ at: e.at, heading: e.heading, side: e.side === 'defender' ? Side.Defender : Side.Attacker, unit: e.unit });
    }
  }
  return out;
}
