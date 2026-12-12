// Fire at aircraft, from the `airShot` events (plan M18): a flak gun's tracers climbing to the
// aircraft and a flak burst near it (on it on a hit); a machine gun's or a cannon's tracers,
// which only spark where they hit (plan M22); a missile's white smoke trail curving up to it
// and its burst there; and a burst where an aircraft was shot down. Pure (times in
// render ms, points in m), so it's tested without Pixi; `FlightLayer` draws it.
import type { Look, TickEvents, Vec2 } from '../bridge/protocol';

/** How long a flak round climbs, and a missile flies, ms. */
export const FLAK_MS = 350;
export const MISSILE_MS = 1300;
/** How long a burst shows after the round gets there, ms; a missile's trail hangs longer. */
export const BURST_MS = 700;
export const SPARK_MS = 160;
export const TRAIL_MS = 2800;
/** A downed aircraft's burst, ms. */
export const DOWNED_MS = 900;
/** A miss bursts this far off the aircraft at most, m. */
export const MISS_M = 14;
/** At most this many shots live at once; the oldest go first. */
export const MAX_AIR_SHOTS = 300;

/** What a shot leaves where it ends: a flak gun's burst, a missile's after its smoke trail, or
 * for a bullet or a plain shell a spark on a hit and nothing on a miss. */
export type AirRound = 'flak' | 'missile' | 'bullet';

export type AirShot = {
  from: Vec2;
  to: Vec2;
  /** Where it bursts: on the aircraft on a hit, off it on a miss. */
  burst: Vec2;
  side: 0 | 1;
  round: AirRound;
  hit: boolean;
  startMs: number;
  flightMs: number;
  /** How the missile's trail bends, −1 to 1 (one way or the other). */
  bend: number;
};

export type Downed = { at: Vec2; startMs: number };

type Random = () => number;

export class AirFire {
  readonly shots: AirShot[] = [];
  readonly downed: Downed[] = [];

  constructor(
    private readonly looks: readonly Look[],
    private readonly random: Random = Math.random,
  ) {}

  /** The steps behind a snapshot at `tick`, received at `nowMs`, each at its own time (as
   * `Effects.add`). */
  add(events: readonly TickEvents[], tick: number, tickMs: number, nowMs: number): void {
    for (const step of events) {
      const startMs = nowMs - (tick - 1 - step.tick) * tickMs;
      for (const e of step.events) {
        if (e.kind === 'airShot') {
          const look = this.looks[e.weapon];
          const round = look === 'missile' || look === 'flak' ? look : 'bullet';
          const a = this.random() * Math.PI * 2;
          const off = e.hit ? 0 : 4 + this.random() * (MISS_M - 4);
          this.shots.push({
            from: e.from,
            to: e.to,
            burst: { x: e.to.x + Math.cos(a) * off, y: e.to.y + Math.sin(a) * off },
            side: e.side === 'defender' ? 0 : 1,
            round,
            hit: e.hit,
            startMs,
            flightMs: round === 'missile' ? MISSILE_MS : FLAK_MS,
            bend: this.random() * 2 - 1,
          });
        } else if (e.kind === 'aircraftDowned') {
          this.downed.push({ at: e.at, startMs });
        }
      }
    }
    if (this.shots.length > MAX_AIR_SHOTS) this.shots.splice(0, this.shots.length - MAX_AIR_SHOTS);
  }

  expire(nowMs: number): void {
    const done = (s: AirShot) => nowMs - s.startMs > s.flightMs + lastsMs(s);
    let n = 0;
    while (n < this.shots.length && done(this.shots[n] as AirShot)) n++;
    if (n > 0) this.shots.splice(0, n);
    let d = 0;
    while (d < this.downed.length && nowMs - (this.downed[d]?.startMs ?? 0) > DOWNED_MS) d++;
    if (d > 0) this.downed.splice(0, d);
  }
}

/** How long what a shot leaves shows, ms: a bullet that missed leaves nothing. */
function lastsMs(shot: AirShot): number {
  switch (shot.round) {
    case 'missile':
      return TRAIL_MS;
    case 'flak':
      return BURST_MS;
    case 'bullet':
      return shot.hit ? SPARK_MS : 0;
  }
}

/** Where a missile is `t` (0–1) of its way: on a curve from its launcher up to its burst,
 * bent to one side. */
export function missileAt(shot: AirShot, t: number): Vec2 {
  const { from, burst } = shot;
  const dx = burst.x - from.x;
  const dy = burst.y - from.y;
  const len = Math.hypot(dx, dy) || 1;
  // The control point: halfway, pushed out across the line by a share of its length.
  const c = { x: from.x + dx / 2 - (dy / len) * len * 0.25 * shot.bend, y: from.y + dy / 2 + (dx / len) * len * 0.25 * shot.bend };
  const u = 1 - t;
  return { x: u * u * from.x + 2 * u * t * c.x + t * t * burst.x, y: u * u * from.y + 2 * u * t * c.y + t * t * burst.y };
}

/** How far a shot is at `nowMs`: 0–1 while it flies, then its burst's age (0–1); none
 * before it starts or once it's done. */
export function airShotPhase(shot: AirShot, nowMs: number): { flying: number } | { bursting: number } | undefined {
  const t = nowMs - shot.startMs;
  if (t < 0) return undefined;
  if (t < shot.flightMs) return { flying: t / shot.flightMs };
  const after = t - shot.flightMs;
  const lasts = lastsMs(shot);
  return lasts > 0 && after <= lasts ? { bursting: after / lasts } : undefined;
}
