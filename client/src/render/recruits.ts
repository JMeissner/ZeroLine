// Squads bought during the assault (plan M24): a ring where each appears, and the way it
// still has to go, until it's there. Pure, so it's tested without Pixi.
import type { SquadRef, TickEvents, Vec2 } from '../bridge/protocol';
import { sameRef, Side, type Snapshot, type SquadStatus, type Viewer } from '../bridge/snapshot';

/** How long a ring spreads, ms. */
export const PULSE_MS = 900;

/** Where the squad came from, and whether it has set off: until then it may stand still
 * without having arrived. */
type Trip = { ref: SquadRef; from: Vec2; stage: 'leaving' | 'onTheWay' };

export type Pulse = { at: Vec2; side: Side; startMs: number };
export type Way = { from: Vec2; to: Vec2; side: Side };

/** What a squad does once it's where it was sent. */
const THERE: readonly SquadStatus[] = ['holding', 'arrived', 'garrisoned'];

export class Recruits {
  private trips: Trip[] = [];
  private rings: Pulse[] = [];

  addEvents(events: readonly TickEvents[], nowMs: number): void {
    for (const { events: list } of events) {
      for (const e of list) {
        if (e.kind !== 'squadRecruited') continue;
        this.trips.push({ ref: e.squad, from: e.at, stage: 'leaving' });
        this.rings.push({ at: e.at, side: e.side === 'attacker' ? Side.Attacker : Side.Defender, startMs: nowMs });
      }
    }
  }

  /** The viewer's own squads still on their way (the enemy's orders aren't known). Looks at
   * each new snapshot once: a trip ends when its squad is there, or gone. */
  ways(snapshot: Snapshot): Way[] {
    const out: Way[] = [];
    this.trips = this.trips.filter((trip) => {
      const squad = snapshot.squads.find((s) => sameRef(s.ref, trip.ref));
      if (!squad || !own(squad.side, snapshot.viewer)) return false;
      const there = THERE.includes(squad.status);
      if (there && trip.stage === 'onTheWay') return false;
      if (!there) {
        trip.stage = 'onTheWay';
        out.push({ from: trip.from, to: squad.target, side: squad.side });
      }
      return true;
    });
    return out;
  }

  /** The rings spreading at `nowMs`, each with how far along it is, 0–1. */
  pulses(nowMs: number): { ring: Pulse; t: number }[] {
    this.rings = this.rings.filter((r) => nowMs - r.startMs < PULSE_MS);
    return this.rings.map((ring) => ({ ring, t: Math.max(0, (nowMs - ring.startMs) / PULSE_MS) }));
  }
}

function own(side: Side, viewer: Viewer): boolean {
  return viewer === 'all' || viewer === side;
}
