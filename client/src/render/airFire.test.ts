import { describe, expect, it } from 'vitest';
import type { PresentationEvent, TickEvents } from '../bridge/protocol';
import { AirFire, airShotPhase, BURST_MS, FLAK_MS, MISS_M, MISSILE_MS, missileAt, SPARK_MS, TRAIL_MS } from './airFire';

function shot(weapon: number, hit: boolean): PresentationEvent {
  return { kind: 'airShot', from: { x: 0, y: 0 }, to: { x: 100, y: 0 }, weapon, side: 'defender', hit };
}

function events(...list: PresentationEvent[]): TickEvents[] {
  return [{ tick: 9, events: list }];
}

describe('fire at aircraft', () => {
  // Weapon 0 a flak gun, weapon 1 a missile.
  const fire = () => new AirFire(['flak', 'missile'], () => 0.5);

  it('bursts on the aircraft on a hit and off it on a miss', () => {
    const f = fire();
    f.add(events(shot(0, true), shot(0, false)), 10, 50, 1000);
    const [hit, miss] = f.shots;
    expect(hit?.burst).toEqual({ x: 100, y: 0 });
    const off = Math.hypot((miss?.burst.x ?? 0) - 100, miss?.burst.y ?? 0);
    expect(off).toBeGreaterThan(3.9);
    expect(off).toBeLessThanOrEqual(MISS_M);
  });

  it('a gun climbs fast and bursts, a missile flies longer and leaves its trail', () => {
    const f = fire();
    f.add(events(shot(0, true), shot(1, true)), 10, 50, 1000);
    const [flak, missile] = f.shots;
    if (!flak || !missile) throw new Error('two shots');
    expect(flak.round).toBe('flak');
    expect(missile.round).toBe('missile');
    expect(airShotPhase(flak, 1000 + FLAK_MS / 2)).toEqual({ flying: 0.5 });
    expect(airShotPhase(flak, 1000 + FLAK_MS + BURST_MS / 2)).toEqual({ bursting: 0.5 });
    expect(airShotPhase(missile, 1000 + MISSILE_MS / 2)).toEqual({ flying: 0.5 });
    f.expire(1000 + FLAK_MS + BURST_MS + 1);
    expect(f.shots).toEqual([missile]);
    f.expire(1000 + MISSILE_MS + TRAIL_MS + 1);
    expect(f.shots).toHaveLength(0);
  });

  it('a bullet leaves no burst: a short spark where it hit, nothing on a miss', () => {
    const f = new AirFire(['bullet'], () => 0.5);
    const shot = (hit: boolean) => ({ kind: 'airShot', from: { x: 0, y: 0 }, to: { x: 100, y: 0 }, weapon: 0, side: 'defender', hit }) as const;
    f.add([{ tick: 9, events: [shot(true), shot(false)] }], 10, 50, 1000);
    const [hit, miss] = f.shots;
    expect(airShotPhase(miss!, 1000 + FLAK_MS / 2)).toEqual({ flying: 0.5 });
    expect(airShotPhase(miss!, 1000 + FLAK_MS)).toBeUndefined();
    expect(airShotPhase(hit!, 1000 + FLAK_MS)).toEqual({ bursting: 0 });
    expect(airShotPhase(hit!, 1000 + FLAK_MS + SPARK_MS + 1)).toBeUndefined();
  });

  it('flies a missile on a curve from its launcher to its burst', () => {
    const f = new AirFire(['missile'], () => 1);
    f.add(events(shot(0, true)), 10, 50, 0);
    const m = f.shots[0];
    if (!m) throw new Error('a missile');
    expect(missileAt(m, 0)).toEqual({ x: 0, y: 0 });
    expect(missileAt(m, 1)).toEqual({ x: 100, y: 0 });
    expect(Math.abs(missileAt(m, 0.5).y)).toBeGreaterThan(5);
  });

  it('remembers a downed aircraft for its burst', () => {
    const f = fire();
    f.add(events({ kind: 'aircraftDowned', at: { x: 5, y: 6 }, aircraft: 0, side: 'attacker', by: 'defender', weapon: 0 }), 10, 50, 0);
    expect(f.downed).toEqual([{ at: { x: 5, y: 6 }, startMs: 0 }]);
    f.expire(10_000);
    expect(f.downed).toHaveLength(0);
  });
});
