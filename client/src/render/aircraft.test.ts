import { describe, expect, it } from 'vitest';
import { Side, type AircraftView } from '../bridge/snapshot';
import { aircraftLook, AircraftTracks, DAMAGED, fallShare, fallSpin, FALL_TURNS, lerpAngle, PUFF_EVERY_MS, PUFF_MS, puffKind, puffLook, Trails } from './aircraft';

function view(over: Partial<AircraftView> = {}): AircraftView {
  return { ref: { index: 1, version: 1 }, side: Side.Attacker, def: 0, health: 1, at: { x: 0, y: 0 }, heading: 0, fallingTicks: undefined, ...over };
}

describe('aircraft', () => {
  it('look like a drone, a missile, an attack jet or a bomber by their id', () => {
    expect(aircraftLook('recon_drone')).toBe('drone');
    expect(aircraftLook('bomber_jet')).toBe('bomber');
    expect(aircraftLook('attack_jet')).toBe('attack');
    expect(aircraftLook('cruise_missile')).toBe('missile');
    expect(aircraftLook('awacs')).toBe('awacs');
    expect(aircraftLook('fighter')).toBe('fighter');
    expect(aircraftLook('loitering_munition')).toBe('loiter');
    expect(aircraftLook('gunship')).toBe('gunship');
    expect(aircraftLook('transport_helicopter')).toBe('transport');
    expect(aircraftLook('transport_plane')).toBe('cargo');
    expect(aircraftLook(undefined)).toBe('bomber');
  });

  it('are drawn between their last two places, the short way round', () => {
    const tracks = new AircraftTracks();
    tracks.update(1, [view({ at: { x: 0, y: 0 }, heading: 3 })]);
    // A new one starts where it is.
    expect([...tracks.poses(0.5)][0]?.pose.at).toEqual({ x: 0, y: 0 });
    tracks.update(2, [view({ at: { x: 10, y: 4 }, heading: -3 })]);
    const [p] = [...tracks.poses(0.5)];
    expect(p?.pose.at).toEqual({ x: 5, y: 2 });
    // From 3 rad to −3 rad goes through π, not through 0.
    expect(Math.abs(Math.cos(p?.pose.heading ?? 0) - Math.cos(Math.PI))).toBeLessThan(0.01);
    // The same snapshot twice changes nothing; a gone one is dropped.
    tracks.update(2, []);
    expect(tracks.size).toBe(1);
    tracks.update(3, []);
    expect(tracks.size).toBe(0);
  });

  it('turn the short way', () => {
    expect(lerpAngle(0, Math.PI / 2, 0.5)).toBeCloseTo(Math.PI / 4);
    expect(lerpAngle(3, -3, 1)).toBeCloseTo(3 + (2 * Math.PI - 6));
  });

  it('fall onto their shadow, spinning faster as they go', () => {
    expect(fallShare(view(), 0.5, 80)).toBeUndefined();
    expect(fallShare(view({ fallingTicks: 0 }), 0, 80)).toBe(0);
    expect(fallShare(view({ fallingTicks: 40 }), 0, 80)).toBe(0.5);
    expect(fallShare(view({ fallingTicks: 200 }), 0, 80)).toBe(1);
    expect(fallSpin(1)).toBeCloseTo(FALL_TURNS * 2 * Math.PI);
    expect(fallSpin(0.5)).toBeLessThan(fallSpin(1) / 2);
  });
});

describe('smoke trails', () => {
  it('only the damaged and the falling leave', () => {
    const trails = new Trails();
    trails.drop('a', 'bomber', view({ health: DAMAGED + 0.01 }), { x: 0, y: 0 }, 0);
    expect(trails.puffs).toHaveLength(0);
    trails.drop('a', 'bomber', view({ health: 0.3 }), { x: 0, y: 0 }, 0);
    trails.drop('a', 'bomber', view({ health: 0.3 }), { x: 1, y: 0 }, PUFF_EVERY_MS / 2);
    expect(trails.puffs).toHaveLength(1);
    trails.drop('a', 'bomber', view({ health: 0.3 }), { x: 2, y: 0 }, PUFF_EVERY_MS);
    expect(trails.puffs).toHaveLength(2);
    // A falling one, twice as often, burning.
    trails.drop('b', 'bomber', view({ health: 0, fallingTicks: 3 }), { x: 0, y: 0 }, 0);
    trails.drop('b', 'bomber', view({ health: 0, fallingTicks: 3 }), { x: 0, y: 0 }, PUFF_EVERY_MS / 2);
    expect(trails.puffs.filter((p) => p.kind === 'burning')).toHaveLength(2);
  });

  it('a missile trails its exhaust, short-lived, and smoke once it is damaged', () => {
    expect(puffKind('missile', view())).toBe('exhaust');
    expect(puffKind('bomber', view())).toBeUndefined();
    expect(puffKind('missile', view({ health: 0.3 }))).toBe('smoke');
    expect(puffKind('missile', view({ health: 0, fallingTicks: 1 }))).toBe('burning');
    const trails = new Trails();
    trails.drop('m', 'missile', view(), { x: 0, y: 0 }, 0);
    const p = trails.puffs[0];
    if (!p) throw new Error('a puff');
    expect(puffLook(p, PUFF_MS / 2).alpha).toBe(0);
  });

  it('grow and fade, then are gone', () => {
    const trails = new Trails();
    trails.drop('a', 'bomber', view({ health: 0.2 }), { x: 0, y: 0 }, 0);
    const p = trails.puffs[0];
    if (!p) throw new Error('a puff');
    expect(puffLook(p, PUFF_MS / 2).radius).toBeGreaterThan(puffLook(p, 0).radius);
    expect(puffLook(p, PUFF_MS).alpha).toBe(0);
    trails.expire(PUFF_MS + 1);
    expect(trails.puffs).toHaveLength(0);
  });
});
