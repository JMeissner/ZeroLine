// What comes down and what flies over (plan M11.3d, Decision 9; plan M15, Decision 10):
// shells onto their blasts, each straight from its gun as seen from above, rising and falling
// over its shadow; a plane from its air entry, turning in onto an air strike's line and on
// over its bombs; and a recon drone that flies out from its station, joins its circle along
// a tangent, circles while its reveal lasts and leaves it along a tangent home. A strike from
// overhead (no origin) comes in over its side's edge instead: the defender's from the left,
// the enemy's from the right. Client-only and pure (times in render ms, points in m), so
// it's tested without Pixi; `FlightLayer` draws it.
import { pathLength, poseAlong } from '../bridge/planePath';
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
/** A plane keeps flying this long after its last bomb, ms. */
export const PLANE_AFTER_MS = 4000;
/** A strike with one bomb flies its line this fast, ms for the whole line. */
export const PLANE_LINE_MS = 1500;
/** Planes and drones are drawn this far past the map's edge, m (so they slide in). */
export const FLIGHT_MARGIN_M = 40;
/** A drone circles at this fraction of its reveal's radius, a lap in this many ms. */
export const DRONE_ORBIT = 0.4;
export const DRONE_LAP_MS = 9000;
/** A drone flies back out over its side's edge at this speed, m/s. */
export const DRONE_SPEED = 80;

export type Bounds = { width: number; height: number };

/** Where something is and which way it points (radians, 0 = +x). */
export type Pose = { at: Vec2; heading: number };

export function lerp(a: Vec2, b: Vec2, t: number): Vec2 {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

function headingOf(from: Vec2, to: Vec2): number {
  return Math.atan2(to.y - from.y, to.x - from.x);
}

function inside(p: Vec2, bounds: Bounds, margin = 0): boolean {
  return p.x >= -margin && p.y >= -margin && p.x <= bounds.width + margin && p.y <= bounds.height + margin;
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

/**
 * An air strike's plane: it flies the line `from` → `to` at a constant speed, over bomb
 * *i* of *n* (at `(i + 0.5) / n` along the line, as the sim drops them) at its tick, the
 * first at `firstMs` and the last at `endMs`. Beyond the line it keeps flying straight.
 * Before the line it comes along `approach`, its way from the air entry (`planePath`, whose
 * last two points are the line's): at the entry at `castMs`, slowing evenly to the line's
 * speed as it reaches the line. Without one, along the line from before it.
 */
export type Plane = {
  side: Side;
  from: Vec2;
  to: Vec2;
  firstMs: number;
  endMs: number;
  impacts: number;
  approach?: { path: readonly Vec2[]; castMs: number } | undefined;
};

/** How far along its line (0 at `from`, 1 at `to`) the plane is at `nowMs`. */
export function planeFraction(plane: Plane, nowMs: number): number {
  const { firstMs, endMs, impacts: n } = plane;
  if (n <= 1 || endMs <= firstMs) return 0.5 + (nowMs - firstMs) / PLANE_LINE_MS;
  return (0.5 + ((n - 1) * (nowMs - firstMs)) / (endMs - firstMs)) / n;
}

/** When the plane reaches its line's start, ms, and its speed along the line, m per ms. */
function lineTiming(plane: Plane): { atFromMs: number; speed: number } {
  const { firstMs, endMs, impacts: n } = plane;
  const length = Math.hypot(plane.to.x - plane.from.x, plane.to.y - plane.from.y);
  if (n <= 1 || endMs <= firstMs) return { atFromMs: firstMs - 0.5 * PLANE_LINE_MS, speed: length / PLANE_LINE_MS };
  const lineMs = (n * (endMs - firstMs)) / (n - 1);
  return { atFromMs: firstMs - 0.5 * (lineMs / n), speed: length / lineMs };
}

/** How far along its way in the plane has come `t` ms after leaving its entry, to cover
 * `length` m in `span` ms and end at `speed` m per ms: slowing (or speeding up) evenly, so
 * it reaches the line at the line's speed. One that would have to start backwards starts
 * from still instead. */
export function approachDistance(t: number, span: number, length: number, speed: number): number {
  if (span <= 0) return length;
  const tt = Math.min(span, Math.max(0, t));
  const start = (2 * length - speed * span) / span;
  if (start < 0) return length * (tt / span) ** 2;
  const accel = (speed * span - length) / (span * span);
  return accel * tt * tt + start * tt;
}

/** Where the plane is at `nowMs`; none once it's gone (past the map, or `PLANE_AFTER_MS`
 * after its last bomb) or before it reaches the map. */
export function planePose(plane: Plane, nowMs: number, bounds: Bounds): Pose | undefined {
  if (nowMs > plane.endMs + PLANE_AFTER_MS) return undefined;
  const fraction = planeFraction(plane, nowMs);
  const { approach } = plane;
  if (fraction < 0 && approach && approach.path.length > 2) {
    // Not on the line yet: on its way in from the entry, as far as it has flown.
    const { atFromMs, speed } = lineTiming(plane);
    const upTo = approach.path.length - 2;
    const length = pathLength(approach.path, upTo);
    const flown = approachDistance(nowMs - approach.castMs, atFromMs - approach.castMs, length, speed);
    const pose = poseAlong(approach.path, flown, upTo);
    return inside(pose.at, bounds, FLIGHT_MARGIN_M) ? pose : undefined;
  }
  const at = lerp(plane.from, plane.to, fraction);
  if (!inside(at, bounds, FLIGHT_MARGIN_M)) return undefined;
  return { at, heading: headingOf(plane.from, plane.to) };
}

/** A drone's life, as the frames see it. In orbit it waits for the viewer's reveal to show
 * (an enemy's never does), then circles until it's gone, or its time is up. */
export type DronePhase =
  | { phase: 'inbound' }
  | { phase: 'orbit'; reveal: 'awaited' | 'seen' }
  | { phase: 'outbound'; since: number };

/** A recon drone: from `home` (its station; past its side's edge, `offMapX`, for one from
 * overhead) to circle `center`, arriving at `arriveMs`, at most until `endsMs`, then back
 * to `home`. */
export type Drone = {
  side: Side;
  center: Vec2;
  radius: number;
  home: Vec2;
  startMs: number;
  arriveMs: number;
  endsMs: number;
  state: DronePhase;
};

/** Whether the viewer's reveal at the drone's point shows this frame. */
export type RevealSeen = 'shown' | 'none';

/** The drone at `nowMs`, or none once it's flown home. */
export function stepDrone(drone: Drone, nowMs: number, reveal: RevealSeen): Drone | undefined {
  let { state } = drone;
  if (state.phase === 'inbound' && nowMs >= drone.arriveMs) state = { phase: 'orbit', reveal: 'awaited' };
  if (state.phase === 'orbit') {
    if (state.reveal === 'awaited' && reveal === 'shown') state = { phase: 'orbit', reveal: 'seen' };
    const over = state.reveal === 'seen' && reveal === 'none';
    if (over || nowMs >= drone.endsMs) state = { phase: 'outbound', since: nowMs };
  }
  if (state.phase === 'outbound' && nowMs - state.since >= outbound(drone, state.since).ms) return undefined;
  return state === drone.state ? drone : { ...drone, state };
}

/** The tangent angle on a circle of radius `r` round `center` for a drone circling it
 * counterclockwise (in map coordinates) and `point` outside it: where it joins the circle
 * coming from `point` (`join`), or leaves it for `point` (`leave`); none with `point` inside. */
function tangentAngle(center: Vec2, r: number, point: Vec2, way: 'join' | 'leave'): number | undefined {
  const d = Math.hypot(point.x - center.x, point.y - center.y);
  if (d <= r) return undefined;
  const alpha = headingOf(center, point);
  const beta = Math.acos(r / d);
  return way === 'join' ? alpha + beta : alpha - beta;
}

/** The angle round the center the drone joins its orbit at: where the tangent from its home
 * meets it, so it flies straight on into its circle. */
function joinAngle(drone: Drone): number {
  return tangentAngle(drone.center, drone.radius * DRONE_ORBIT, drone.home, 'join') ?? headingOf(drone.center, drone.home);
}

function orbitAt(drone: Drone, angle: number): Vec2 {
  const r = drone.radius * DRONE_ORBIT;
  return { x: drone.center.x + Math.cos(angle) * r, y: drone.center.y + Math.sin(angle) * r };
}

function orbitAngle(drone: Drone, nowMs: number): number {
  return joinAngle(drone) + (2 * Math.PI * Math.max(0, nowMs - drone.arriveMs)) / DRONE_LAP_MS;
}

function orbitPose(drone: Drone, nowMs: number): Pose {
  const a = orbitAngle(drone, nowMs);
  return { at: orbitAt(drone, a), heading: a + Math.PI / 2 };
}

/** Where the drone is at `nowMs`, in its current phase. */
export function dronePose(drone: Drone, nowMs: number): Pose {
  const { state } = drone;
  switch (state.phase) {
    case 'inbound': {
      const join = orbitPose(drone, drone.arriveMs).at;
      const span = drone.arriveMs - drone.startMs;
      const t = span > 0 ? Math.min(1, Math.max(0, (nowMs - drone.startMs) / span)) : 1;
      return { at: lerp(drone.home, join, t), heading: headingOf(drone.home, join) };
    }
    case 'orbit':
      return orbitPose(drone, nowMs);
    case 'outbound': {
      const way = outbound(drone, state.since);
      if (nowMs < way.leaveMs) return orbitPose(drone, nowMs);
      const t = way.straightMs > 0 ? Math.min(1, Math.max(0, (nowMs - way.leaveMs) / way.straightMs)) : 1;
      return { at: lerp(way.from, drone.home, t), heading: headingOf(way.from, drone.home) };
    }
  }
}

/** The drone's way back from being told to leave at `sinceMs`: on round its circle to where
 * the tangent toward `home` leaves it (`leaveMs`), then straight home at `DRONE_SPEED`; `ms`
 * all of it. */
function outbound(drone: Drone, sinceMs: number): { from: Vec2; leaveMs: number; straightMs: number; ms: number } {
  const now = orbitAngle(drone, sinceMs);
  const leave = tangentAngle(drone.center, drone.radius * DRONE_ORBIT, drone.home, 'leave');
  const sweep = leave === undefined ? 0 : (((leave - now) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  const leaveMs = sinceMs + (sweep / (2 * Math.PI)) * DRONE_LAP_MS;
  const from = orbitAt(drone, now + sweep);
  const straightMs = (Math.hypot(drone.home.x - from.x, drone.home.y - from.y) / DRONE_SPEED) * 1000;
  return { from, leaveMs, straightMs, ms: leaveMs - sinceMs + straightMs };
}
