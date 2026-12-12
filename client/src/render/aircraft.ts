// What flies, as the frames see it (plan M18): each aircraft from the snapshot, drawn between
// its last two places like an agent; one shot down spinning and sinking onto its shadow; and
// the smoke a damaged or falling one trails. Pure (times in render ms, points in m), so it's
// tested without Pixi; `FlightLayer` draws it.
import type { Vec2 } from '../bridge/protocol';
import type { AircraftView } from '../bridge/snapshot';

/** How an aircraft kind is drawn, decided by the client from its id (content doesn't say):
 * a bomber's silhouette, an attack jet's, a drone's or a cruise missile's (plan M20); an
 * AWACS's, a fighter's or a loitering munition's (plan M21); a gunship's, a transport
 * helicopter's or a transport plane's, `cargo` (plan M22). A kind not known yet is drawn as
 * a bomber. */
export type AircraftLook = 'bomber' | 'attack' | 'drone' | 'missile' | 'awacs' | 'fighter' | 'loiter' | 'gunship' | 'transport' | 'cargo';

export function aircraftLook(id: string | undefined): AircraftLook {
  if (id === undefined) return 'bomber';
  if (id.includes('loitering')) return 'loiter';
  if (id.includes('gunship')) return 'gunship';
  if (id.includes('helicopter')) return 'transport';
  if (id.includes('transport')) return 'cargo';
  if (id.includes('awacs')) return 'awacs';
  if (id.includes('fighter')) return 'fighter';
  if (id.includes('drone')) return 'drone';
  if (id.includes('missile')) return 'missile';
  if (id.includes('attack')) return 'attack';
  return 'bomber';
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

  /** Each aircraft, where it's drawn `alpha` of the way from its last place, and how far it
   * came since, m. */
  *poses(alpha: number): Generator<{ key: string; view: AircraftView; pose: Pose; moved: number }> {
    for (const [key, { prev, cur }] of this.tracks) {
      yield {
        key,
        view: cur,
        moved: Math.hypot(cur.at.x - prev.at.x, cur.at.y - prev.at.y),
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

/** What a puff is: a damaged one's black smoke, a burning one's (darker, bigger), or a
 * missile's white exhaust (smaller, quicker to fade). */
export type PuffKind = 'smoke' | 'burning' | 'exhaust';

/** One puff: where, since when, and what it is. */
export type Puff = { at: Vec2; startMs: number; kind: PuffKind };

/** What `look` trails behind it as `view` has it: a falling one burns, a damaged one smokes,
 * a missile leaves its exhaust; anything else nothing. */
export function puffKind(look: AircraftLook, view: AircraftView): PuffKind | undefined {
  if (view.fallingTicks !== undefined) return 'burning';
  if (view.health < DAMAGED) return 'smoke';
  return look === 'missile' ? 'exhaust' : undefined;
}

/** The trails: a puff behind each damaged, falling or missile aircraft every so often. */
export class Trails {
  readonly puffs: Puff[] = [];
  private readonly last = new Map<string, number>();

  /** Drops a puff at `at` for aircraft `key` (drawn as `look`) if one is due. */
  drop(key: string, look: AircraftLook, view: AircraftView, at: Vec2, nowMs: number): void {
    const kind = puffKind(look, view);
    if (kind === undefined) return;
    const every = kind === 'smoke' ? PUFF_EVERY_MS : PUFF_EVERY_MS / 2;
    const last = this.last.get(key) ?? -Infinity;
    if (nowMs - last < every) return;
    this.last.set(key, nowMs);
    this.puffs.push({ at, startMs: nowMs, kind });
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

/** How each kind of puff starts (m across, opacity) and how much of `PUFF_MS` it lasts. */
const PUFF: Record<PuffKind, { radius: number; alpha: number; lasts: number }> = {
  smoke: { radius: 1.6, alpha: 0.5, lasts: 1 },
  burning: { radius: 2.5, alpha: 0.7, lasts: 1 },
  exhaust: { radius: 1.4, alpha: 0.8, lasts: 0.5 },
};

/** A puff's size (m) and how opaque it is at `nowMs`: it grows and fades. */
export function puffLook(p: Puff, nowMs: number): { radius: number; alpha: number } {
  const look = PUFF[p.kind];
  const t = Math.min(1, Math.max(0, (nowMs - p.startMs) / (PUFF_MS * look.lasts)));
  return { radius: look.radius + PUFF_GROWS_M * look.lasts * t, alpha: look.alpha * (1 - t) };
}
