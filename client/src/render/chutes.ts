// Paratroopers on their way down (plan M22), from the `jumped` events: each trooper leaves the
// plane a moment after the one before, opens his parachute, and drifts down onto the spot the
// sim drew for him, landing when the sim puts his squad on the ground. Pure (times in render
// ms, points in m), so it's tested without Pixi; `FlightLayer` draws it.
import type { TickEvents, Vec2 } from '../bridge/protocol';

/** The sim's fixed rate: the event's time is in seconds. */
const TICKS_PER_SECOND = 20;
/** The last man jumps after this share of the way down. */
const STREAM = 0.25;
/** A parachute is open after this share of its own fall. */
export const OPENING = 0.18;

/** One trooper: where he jumped, where he lands, and when (render ms). */
export type Chute = { from: Vec2; to: Vec2; side: 0 | 1; startMs: number; landMs: number };

/** A trooper in the air: over which spot, how high (1 at the plane, 0 down), and how far his
 * parachute is open (0–1). */
export type ChutePose = { at: Vec2; height: number; open: number };

export class Chutes {
  readonly chutes: Chute[] = [];

  /** The steps behind a snapshot at `tick`, received at `nowMs`, each at its own time (as
   * `AirFire.add`). */
  add(events: readonly TickEvents[], tick: number, tickMs: number, nowMs: number): void {
    for (const step of events) {
      const jumpMs = nowMs - (tick - 1 - step.tick) * tickMs;
      for (const e of step.events) {
        if (e.kind !== 'jumped') continue;
        const fallMs = e.seconds * TICKS_PER_SECOND * tickMs;
        const n = e.points.length;
        e.points.forEach((to, i) => {
          this.chutes.push({
            from: e.from,
            to,
            side: e.side === 'defender' ? 0 : 1,
            startMs: jumpMs + (n > 1 ? (i / (n - 1)) * STREAM * fallMs : 0),
            landMs: jumpMs + fallMs,
          });
        });
      }
    }
  }

  /** Drops those who have landed. */
  expire(nowMs: number): void {
    for (let i = this.chutes.length - 1; i >= 0; i--) if (nowMs >= (this.chutes[i]?.landMs ?? 0)) this.chutes.splice(i, 1);
  }
}

/** Where a trooper is at `nowMs`; none before he jumps or once he's down. Most of the way
 * across comes early, while he still has the plane's speed. */
export function chutePose(c: Chute, nowMs: number): ChutePose | undefined {
  if (nowMs < c.startMs || nowMs >= c.landMs) return undefined;
  const t = (nowMs - c.startMs) / Math.max(1, c.landMs - c.startMs);
  const across = 1 - (1 - t) * (1 - t);
  return {
    at: { x: c.from.x + (c.to.x - c.from.x) * across, y: c.from.y + (c.to.y - c.from.y) * across },
    height: 1 - t,
    open: Math.min(1, t / OPENING),
  };
}
