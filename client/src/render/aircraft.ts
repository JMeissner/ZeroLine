// What flies, as the frames see it (plan M18): each aircraft from the snapshot, drawn between
// its last two places like an agent; one shot down spinning and sinking onto its shadow; and
// the smoke a damaged or falling one trails. Pure (times in render ms, points in m), so it's
// tested without Pixi; `FlightLayer` draws it.
import type { Vec2 } from '../bridge/protocol';
import type { AircraftView } from '../bridge/snapshot';

/** How an aircraft kind is drawn, decided by the client from its id (content doesn't say):
 * a bomber's silhouette, or a drone's. A kind not known yet is drawn as a bomber. */
export type AircraftLook = 'bomber' | 'drone';

export function aircraftLook(id: string | undefined): AircraftLook {
  return id !== undefined && id.includes('drone') ? 'drone' : 'bomber';
}

/** Below this share of its health an aircraft trails black smoke. */
export const DAMAGED = 2 / 3;
/** A falling aircraft turns this many times round before it hits the ground. */
export const FALL_TURNS = 1.5;
/** A damaged aircraft drops a smoke puff this often, ms; a falling one twice as often. */
export const PUFF_EVERY_MS = 90;
/** How long a puff hangs, ms, and how big it grows, m. */
export const PUFF_MS = 2600;
export const PUFF_GROWS_M = 6;
/** At most this many puffs hang at once; the oldest go first. */
export const MAX_PUFFS = 400;

export type Pose = { at: Vec2; heading: number };

/** An aircraft between two snapshots. */
type Track = { prev: AircraftView; cur: AircraftView };

function keyOf(a: AircraftView): string {
  return `${a.ref.index}:${a.ref.version}`;
}

/** The way from `a` to `b` turned `t` of the shorter way round, rad. */
export function lerpAngle(a: number, b: number, t: number): number {
  const d = Math.atan2(Math.sin(b - a), Math.cos(b - a));
  return a + d * t;
}

/** How far down a falling aircraft is (0 just hit, 1 on the ground) `alpha` of a tick after
 * its snapshot, out of a fall of `fallTicks`; none for one that flies. */
export function fallShare(view: AircraftView, alpha: number, fallTicks: number): number | undefined {
  if (view.fallingTicks === undefined) return undefined;
  return Math.min(1, (view.fallingTicks + alpha) / Math.max(1, fallTicks));
}

/** Its spin so far, rad: slow at first, faster as it falls. */
export function fallSpin(share: number): number {
  return share * share * FALL_TURNS * Math.PI * 2;
}

/** The aircraft from snapshot to snapshot: each drawn from where it was to where it is. */
export class AircraftTracks {
  private readonly tracks = new Map<string, Track>();
  private tick = -1;

  /** Takes a snapshot's aircraft (once per snapshot): a new one starts where it is, a gone
   * one is dropped. */
  update(tick: number, aircraft: readonly AircraftView[]): void {
    if (tick === this.tick) return;
    this.tick = tick;
    const seen = new Set<string>();
    for (const a of aircraft) {
      const key = keyOf(a);
      seen.add(key);
      const old = this.tracks.get(key);
      this.tracks.set(key, { prev: old?.cur ?? a, cur: a });
    }
    for (const key of [...this.tracks.keys()]) if (!seen.has(key)) this.tracks.delete(key);
  }

  /** Each aircraft and where it's drawn `alpha` of the way from its last place. */
  *poses(alpha: number): Generator<{ key: string; view: AircraftView; pose: Pose }> {
    for (const [key, { prev, cur }] of this.tracks) {
      yield {
        key,
        view: cur,
        pose: {
          at: { x: prev.at.x + (cur.at.x - prev.at.x) * alpha, y: prev.at.y + (cur.at.y - prev.at.y) * alpha },
          heading: lerpAngle(prev.heading, cur.heading, alpha),
        },
      };
    }
  }

  get size(): number {
    return this.tracks.size;
  }
}

/** One smoke puff: where, since when, and whether it's a burning one's (darker, bigger). */
export type Puff = { at: Vec2; startMs: number; burning: boolean };

/** The smoke trails: a puff behind each damaged or falling aircraft every so often. */
export class Trails {
  readonly puffs: Puff[] = [];
  private readonly last = new Map<string, number>();

  /** Drops a puff at `at` for aircraft `key` if one is due. */
  drop(key: string, view: AircraftView, at: Vec2, nowMs: number): void {
    const burning = view.fallingTicks !== undefined;
    if (!burning && view.health >= DAMAGED) return;
    const every = burning ? PUFF_EVERY_MS / 2 : PUFF_EVERY_MS;
    const last = this.last.get(key) ?? -Infinity;
    if (nowMs - last < every) return;
    this.last.set(key, nowMs);
    this.puffs.push({ at, startMs: nowMs, burning });
    if (this.puffs.length > MAX_PUFFS) this.puffs.splice(0, this.puffs.length - MAX_PUFFS);
  }

  /** Drops the puffs that have faded by `nowMs`. */
  expire(nowMs: number): void {
    let n = 0;
    while (n < this.puffs.length && nowMs - (this.puffs[n]?.startMs ?? 0) > PUFF_MS) n++;
    if (n > 0) this.puffs.splice(0, n);
    if (this.last.size > 64) this.last.clear();
  }
}

/** A puff's size (m) and how opaque it is at `nowMs`: it grows and fades. */
export function puffLook(p: Puff, nowMs: number): { radius: number; alpha: number } {
  const t = Math.min(1, Math.max(0, (nowMs - p.startMs) / PUFF_MS));
  return { radius: (p.burning ? 2.5 : 1.6) + PUFF_GROWS_M * t, alpha: (p.burning ? 0.7 : 0.5) * (1 - t) };
}
