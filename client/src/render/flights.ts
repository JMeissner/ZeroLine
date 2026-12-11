// What comes down (plan M11.3d, Decision 9; plan M15, Decision 10): shells onto their
// blasts, each straight from its gun as seen from above, rising and falling over its shadow;
// a shell from overhead (no origin) in over its side's edge: the defender's from the left,
// the enemy's from the right. The aircraft are the sim's since M18 (`aircraft.ts`).
// Client-only and pure (times in render ms, points in m), so it's tested without Pixi;
// `FlightLayer` draws it.
import type { Vec2 } from '../bridge/protocol';
import { fogVisible, Side, type Viewer } from '../bridge/snapshot';
import { AIRCRAFT_SHADOW_PX as SHADOW_OFFSET_PX } from './palette';

/** A bomb shows over its last this many ms before it lands. */
export const SHELL_MS = 600;
/** An artillery shell flies in over its side's edge at this speed, m/s, but for at most
 * this many ms (the snapshot lists impacts 1.5 s ahead); both in sim time, at 1x. */
export const SHELL_SPEED = 500;
export const SHELL_MAX_MS = 1400;
/** How high an artillery shell flies in above its shadow, screen px. */
export const SHELL_FALL_PX = 150;
/** A shell high up is drawn up to this much larger (nearer the eye) than on the ground. */
export const SHELL_HIGH_SCALE = 0.6;
/** A shell from overhead comes in from this far past its side's edge, m. */
export const FLIGHT_MARGIN_M = 40;

export type Bounds = { width: number; height: number };

export function lerp(a: Vec2, b: Vec2, t: number): Vec2 {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

/** How far a shell is along its track `msToImpact` before it lands: 0 as it appears, 1 as
 * it lands; none outside its last `flightMs`. */
export function shellFraction(msToImpact: number, flightMs = SHELL_MS): number | undefined {
  if (msToImpact < 0 || msToImpact > flightMs) return undefined;
  return 1 - msToImpact / flightMs;
}

/** The way shadows fall on the ground, a unit vector (down-right, as the planes' are). */
export const LIGHT = (() => {
  const { x, y } = SHADOW_OFFSET_PX;
  const d = Math.hypot(x, y);
  return { x: x / d, y: y / d };
})();

/**
 * A shell or bomb `fraction` of the way down. Seen from above, height only shows as an
 * offset: the shell is drawn `lift` m toward the light from its shadow (up-left, the way
 * the planes are drawn from theirs), and the lift shrinks to 0 at the impact. `shadow`
 * runs along the ground from `groundFrom` onto `impact`.
 */
export type Fall = { shadow: Vec2; body: Vec2; lift: number };

/** Where a shell or bomb is at `fraction` (0 to 1) of its fall from `height` m above
 * `groundFrom` onto `impact`. */
export function shellFall(groundFrom: Vec2, impact: Vec2, height: number, fraction: number): Fall {
  const shadow = lerp(groundFrom, impact, fraction);
  const lift = height * (1 - fraction);
  return { shadow, body: { x: shadow.x - LIGHT.x * lift, y: shadow.y - LIGHT.y * lift }, lift };
}

/** How high a shell's arc rises over its flight: this share of the distance it flies, but
 * never higher than the cap the layer gives. */
export const ARC_SHARE = 0.3;
/** How far a shell's shadow falls from it, per m it's up: seen from straight above, a shell
 * flies a straight line, and only its shadow (and its size) shows how high it is. */
export const ARC_SHADOW = 0.12;

/** Where a shell is at `fraction` (0 to 1) of its arc from `origin` (its gun) onto `impact`:
 * straight along the line between them, `lift` m up on a parabola `apex` m high at the
 * middle, its shadow cast away from the light by `ARC_SHADOW` of that. */
export function shellArc(origin: Vec2, impact: Vec2, apex: number, fraction: number): Fall {
  const body = lerp(origin, impact, fraction);
  const lift = 4 * apex * fraction * (1 - fraction);
  const off = lift * ARC_SHADOW;
  return { body, shadow: { x: body.x + LIGHT.x * off, y: body.y + LIGHT.y * off }, lift };
}

/** How high a shell from `origin` onto `impact` rises: `ARC_SHARE` of the way, at most `cap`. */
export function arcApex(origin: Vec2, impact: Vec2, cap: number): number {
  return Math.min(cap, ARC_SHARE * Math.hypot(impact.x - origin.x, impact.y - origin.y));
}

/** The sight grid the snapshot's fog bits are on. */
export type SightGrid = { width: number; height: number; cellSize: number };

/** Whether the viewer sees the ground at `at`: an enemy shell is drawn only there, so it
 * comes out of the fog and its gun stays hidden. Everything in the `all` view. */
export function groundSeen(fog: Uint32Array, viewer: Viewer, grid: SightGrid, at: Vec2): boolean {
  if (viewer === 'all' || fog.length === 0) return true;
  const x = Math.floor(at.x / grid.cellSize);
  const y = Math.floor(at.y / grid.cellSize);
  if (x < 0 || y < 0 || x >= grid.width || y >= grid.height) return false;
  return fogVisible(fog, grid.width, x, y);
}

/** The x `FLIGHT_MARGIN_M` past a side's edge, where a strike from overhead comes from. */
export function offMapX(side: Side, bounds: Bounds): number {
  return side === Side.Defender ? -FLIGHT_MARGIN_M : bounds.width + FLIGHT_MARGIN_M;
}

/** Where an artillery shell's shadow starts: past its side's edge, level with its point,
 * far enough out that the shell itself (`height` above it, drawn toward the light,
 * `shellFall`) starts past the edge too. */
export function shellStart(impact: Vec2, side: Side, bounds: Bounds, height: number): Vec2 {
  const lean = LIGHT.x * height;
  const x = side === Side.Defender ? -FLIGHT_MARGIN_M + Math.min(0, lean) : bounds.width + FLIGHT_MARGIN_M + Math.max(0, lean);
  return { x, y: impact.y };
}

/** How long an artillery shell is in the air from `start` onto `impact`, ms. */
export function shellFlightMs(start: Vec2, impact: Vec2): number {
  return Math.min(SHELL_MAX_MS, (Math.hypot(impact.x - start.x, impact.y - start.y) / SHELL_SPEED) * 1000);
}
