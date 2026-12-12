// The wrecks destroyed vehicles leave: where each died, which way it faced and whose it
// was, from the `killed` events; and where each downed aircraft crashed (plan M18), from the
// `aircraftCrashed` events. Pure, so it's tested without Pixi; WreckLayer draws them.
import type { CatalogUnit, TickEvents, Vec2 } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { lookOf } from './unitLooks';

export type Wreck = { at: Vec2; heading: number; side: Side; unit: number };

/** A crashed aircraft: where, which way it was heading, whose, and its catalog index. */
export type Crash = { at: Vec2; heading: number; side: Side; aircraft: number };

/** How long a crashed aircraft lies on the ground, m, by its look (a missile or a loitering
 * munition leaves none). */
export const CRASH_M = { bomber: 17, attack: 14, drone: 3.5, missile: 0, awacs: 22, fighter: 13, loiter: 0, gunship: 11, transport: 15, cargo: 20 } as const;

/** The crashes in these steps, in order. */
export function crashesOf(events: readonly TickEvents[]): Crash[] {
  const out: Crash[] = [];
  for (const step of events) {
    for (const e of step.events) {
      if (e.kind !== 'aircraftCrashed') continue;
      out.push({ at: e.at, heading: e.heading, side: e.side === 'defender' ? Side.Defender : Side.Attacker, aircraft: e.aircraft });
    }
  }
  return out;
}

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
