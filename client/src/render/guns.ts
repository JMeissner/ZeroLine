// An ability's guns firing (plan M15): each shell from a gun in the snapshot's `incoming`,
// when it leaves the muzzle and lands, and what the muzzle shows as it fires: a flash, and
// smoke blown out ahead of the barrel that drifts and thins. Shared by the shells in flight
// (`FlightLayer`) and the guns that fire them (`AssetLayer`). Pure, so it's tested without Pixi.
import type { Vec2 } from '../bridge/protocol';
import type { Side, Snapshot } from '../bridge/snapshot';
import type { FrameTime } from './Layer';
import { gunReach } from './assets';
import { shellFlightMs } from './flights';

/** The simulation's fixed rate. */
const TICKS_PER_SECOND = 20;

/** The gun as drawn (`assets.ts`): its muzzle is this far ahead of the gun's middle, m. */
export const GUN_BARREL_M = gunReach();
/** The muzzle flash, ms, and its size, m. */
export const MUZZLE_FLASH_MS = 140;
export const MUZZLE_FLASH_M = 1.6;
/** The muzzle's smoke: how long it lasts, ms; its puffs, how far ahead they're blown and how
 * big they grow, m. */
export const MUZZLE_SMOKE_MS = 1800;
export const SMOKE_PUFFS = [
  { ahead: 0.8, grow: 2.2 },
  { ahead: 2.2, grow: 2.8 },
  { ahead: 3.8, grow: 2.4 },
] as const;
/** The gun recoils as it fires: how long, ms, and how far its barrel runs back, m. */
export const RECOIL_MS = 380;
export const RECOIL_M = 0.9;

/** A shell in the air from a gun, or about to leave it: `key` names it across snapshots. */
export type GunShell = { key: string; side: Side; origin: Vec2; impact: Vec2; launchMs: number; landMs: number; flightMs: number };

/** Each shell landing soon from a strike fired by a gun (`fromGun` says which strikes are:
 * an ability whose look is shells, cast from a building). Its flight in render ms: at
 * fast-forward it crosses faster, as the impacts are listed sooner. */
export function gunShells(snapshot: Snapshot, time: FrameTime, fromGun: (def: number) => boolean): GunShell[] {
  const out: GunShell[] = [];
  for (const impact of snapshot.incoming) {
    const strike = snapshot.strikes[impact.strike];
    if (!strike?.origin || !fromGun(strike.def)) continue;
    const landMs = time.snapshotMs + impact.inTicks * time.tickMs;
    const flightMs = (shellFlightMs(strike.origin, impact.at) * time.tickMs * TICKS_PER_SECOND) / 1000;
    out.push({
      key: `${strike.side}:${strike.def}:${impact.at.x},${impact.at.y}`,
      side: strike.side,
      origin: strike.origin,
      impact: impact.at,
      launchMs: landMs - flightMs,
      landMs,
      flightMs,
    });
  }
  return out;
}

/** The unit vector from `from` toward `to` (+x when they're the same point). */
export function direction(from: Vec2, to: Vec2): Vec2 {
  const d = Math.hypot(to.x - from.x, to.y - from.y);
  return d > 1e-6 ? { x: (to.x - from.x) / d, y: (to.y - from.y) / d } : { x: 1, y: 0 };
}

/** Where a gun at `at` firing toward `toward` has its muzzle. */
export function muzzleOf(at: Vec2, toward: Vec2): Vec2 {
  const dir = direction(at, toward);
  return { x: at.x + dir.x * GUN_BARREL_M, y: at.y + dir.y * GUN_BARREL_M };
}

/** A gun's shot, as its muzzle shows it: where, which way, and since when (render ms). */
export type MuzzleBlast = { at: Vec2; dir: Vec2; sinceMs: number };

/** One round of smoke or flash: where, how big (m) and how strong (0–1). */
export type Puff = { at: Vec2; radius: number; alpha: number };

/** A muzzle's flash: jets of fire as flat polygons `[x0, y0, …]` (m), the one ahead of the
 * barrel long, the two out of its muzzle brake to either side short, and how strong it is. */
export type Flash = { jets: number[][]; alpha: number };

/** The flash at `nowMs`, or none once it's out: at its longest at once, then shrinking. */
export function muzzleFlash(m: MuzzleBlast, nowMs: number): Flash | undefined {
  const t = (nowMs - m.sinceMs) / MUZZLE_FLASH_MS;
  if (t < 0 || t >= 1) return undefined;
  const size = MUZZLE_FLASH_M * (1 - 0.5 * t);
  const side = { x: -m.dir.y, y: m.dir.x };
  const jet = (dir: Vec2, across: Vec2, length: number, width: number): number[] => {
    const tip = { x: m.at.x + dir.x * length, y: m.at.y + dir.y * length };
    const mid = { x: m.at.x + dir.x * length * 0.35, y: m.at.y + dir.y * length * 0.35 };
    const w = width / 2;
    return [m.at.x, m.at.y, mid.x + across.x * w, mid.y + across.y * w, tip.x, tip.y, mid.x - across.x * w, mid.y - across.y * w];
  };
  const back = { x: -side.x, y: -side.y };
  return {
    jets: [jet(m.dir, side, size * 1.8, size * 0.9), jet(side, m.dir, size * 0.8, size * 0.45), jet(back, m.dir, size * 0.8, size * 0.45)],
    alpha: 1 - t,
  };
}

/** The smoke at `nowMs`: puffs blown out ahead of the muzzle, slowing, growing and thinning;
 * none once it's gone. */
export function muzzleSmoke(m: MuzzleBlast, nowMs: number): Puff[] {
  const t = (nowMs - m.sinceMs) / MUZZLE_SMOKE_MS;
  if (t < 0 || t >= 1) return [];
  // Blown out fast, then drifting: most of the way in the first part.
  const out = 1 - (1 - t) ** 3;
  return SMOKE_PUFFS.map((p) => ({
    at: { x: m.at.x + m.dir.x * p.ahead * (0.4 + 0.6 * out), y: m.at.y + m.dir.y * p.ahead * (0.4 + 0.6 * out) },
    radius: 0.6 + p.grow * out,
    alpha: 0.55 * (1 - t) ** 1.5,
  }));
}

/** How far a gun's barrel has run back `sinceMs` after it fired: all the way at once, then
 * easing back out. 0 once it's back. */
export function recoil(msSinceShot: number): number {
  if (msSinceShot < 0 || msSinceShot >= RECOIL_MS) return 0;
  return RECOIL_M * (1 - msSinceShot / RECOIL_MS) ** 2;
}
