// An ability's buildings as the battlefield shows them (plan M15, Decision 11): how long one
// takes to reload and how many rounds it holds, from the catalog, and what's left of each.
// Pure, so it's tested without Pixi.
import type { Catalog, Vec2 } from '../bridge/protocol';

/** The simulation's fixed rate: the catalog's times are in seconds. */
const TICKS_PER_SECOND = 20;

/** What a building of one kind does: its reload (ticks) and its rounds (none: unlimited). */
export type AssetRules = { reloadTicks: number; rounds: number | undefined };

/** Per structure (catalog index): the rules of the first ability cast from it. */
export function assetRules(catalog: Catalog): Map<number, AssetRules> {
  const out = new Map<number, AssetRules>();
  for (const a of catalog.abilities) {
    for (const k of a.assets?.structures ?? []) {
      if (out.has(k)) continue;
      const ammo = a.assets?.ammo;
      out.set(k, { reloadTicks: a.cooldown * TICKS_PER_SECOND, rounds: ammo?.kind === 'rounds' ? ammo.count : undefined });
    }
  }
  return out;
}

/** How much of its reload is left, 0–1 (0: ready). */
export function reloadLeft(readyInTicks: number, reloadTicks: number): number {
  if (reloadTicks <= 0 || readyInTicks <= 0) return 0;
  return Math.min(1, readyInTicks / reloadTicks);
}

/** One pip per round it holds, full for each left; none for unlimited ammo. */
export function ammoPips(ammo: number | undefined, rounds: number | undefined): boolean[] {
  if (rounds === undefined || ammo === undefined) return [];
  return Array.from({ length: rounds }, (_, i) => i < ammo);
}

/** An ability's building, by what it's drawn as: an artillery gun in its pit, a drone
 * station's truck and pad, an air control post's command vehicle in its ring of sandbags;
 * an observation post's tower, seen from above; an air search radar's trailer with its
 * sweeping antenna (plan M19); a helipad, its H and the net tent beside it (plan M22); or the
 * command post's compound (plan M24). */
export type Building = 'gun' | 'station' | 'post' | 'tower' | 'radar' | 'helipad' | 'command';

/** Which building a structure is, by its catalog id; none for the rest. */
export function buildingOf(id: string | undefined): Building | undefined {
  switch (id) {
    case 'artillery_gun':
      return 'gun';
    case 'drone_station':
      return 'station';
    case 'air_control_post':
      return 'post';
    case 'observation_post':
      return 'tower';
    case 'air_search_radar':
      return 'radar';
    case 'helipad':
      return 'helipad';
    case 'command_post':
      return 'command';
    default:
      return undefined;
  }
}

/**
 * How each building is laid out, m, in its own frame (+x the way it faces): the gun's
 * length, its turret's pivot ahead of its middle, and how much of its width the shield
 * spans; the station's truck (across the back) and landing ring (ahead), and the drone parked
 * on it; the post's command vehicle; the radar's trailer, its antenna's span, and how fast it
 * sweeps (rad per s); the helipad's circle, its H (half its width and height) and its tent,
 * beside the pad; the ring of sandbags round the gun and the post (radius,
 * and the gap at the back, rad); the command post's bunker (half its sides, and its sandbag
 * wall's thickness), its dish, its mast and its flag, each with where it stands.
 */
export const BUILDING_M = {
  gun: { length: 4.2, width: 0.8, pivot: 0.12, shield: 0.75, barrel: 4.4 },
  station: { truck: { at: -1.7, length: 2.8, width: 0.5 }, ring: { at: 1.0, radius: 1.5 }, drone: 2.6 },
  post: { vehicle: { length: 4.2, width: 0.55 } },
  tower: { cabin: 1.1, leg: 0.25 },
  radar: { trailer: { length: 4.2, width: 0.5 }, antenna: 5.2, sweep: 0.7 },
  helipad: { ring: 3.4, h: { x: 1.1, y: 1.7 }, tent: { gap: 0.6, length: 5.6, width: 3 } },
  command: {
    bunker: { x: 2.5, y: 1.9, wall: 0.8 },
    dish: { x: -0.9, y: 0.3, r: 0.95 },
    mast: { x: 1.3, y: -0.7, stay: 1.1 },
    flag: { x: 3.1, y: -2.9, pole: 2.3, width: 1.9, height: 1.1 },
  },
  pit: { gun: 2.9, post: 3.7, gap: 0.9 },
} as const;

/** How far ahead of its middle the gun's muzzle is, m (its barrel turns about its pivot). */
export function gunReach(): number {
  const { length, width, pivot, shield, barrel } = BUILDING_M.gun;
  return length * (pivot + (barrel * shield * width) / 2);
}

/** Which way a building faces before it's fired: toward the middle of the map, where the
 * fighting is; +x from the middle itself. */
export function restingFacing(at: Vec2, bounds: { width: number; height: number }): number {
  const dx = bounds.width / 2 - at.x;
  const dy = bounds.height / 2 - at.y;
  return Math.hypot(dx, dy) < 1e-6 ? 0 : Math.atan2(dy, dx);
}

/** A gun's bearing turned from `from` toward `to` (rad) by at most `step`, the short way. */
export function slew(from: number, to: number, step: number): number {
  const diff = Math.atan2(Math.sin(to - from), Math.cos(to - from));
  if (Math.abs(diff) <= step) return to;
  return from + Math.sign(diff) * step;
}

/** The sandbag ring round a gun or post, as arcs `[start, end]` (rad), its gap at the back
 * of `facing`: `bags` bags with small gaps between. */
export function sandbagArcs(facing: number, gap: number, bags: number): [number, number][] {
  const start = facing + Math.PI + gap / 2;
  const span = 2 * Math.PI - gap;
  const each = span / bags;
  return Array.from({ length: bags }, (_, i) => [start + i * each + each * 0.06, start + (i + 1) * each - each * 0.06]);
}
