import { describe, expect, it } from 'vitest';
import units from '../../../content/units.json';
import type { CatalogUnit } from '../bridge/protocol';
import { Side, type SquadView } from '../bridge/snapshot';
import { bodiesBySlot, lookOf, PLAIN } from './unitLooks';

describe('unit looks', () => {
  it('marks the MG, AT, assault, engineer and sniper squads, and leaves the rifle squad plain', () => {
    expect(lookOf('mg_team')).toEqual({ kind: 'marked', marker: 'mg' });
    expect(lookOf('at_team')).toEqual({ kind: 'marked', marker: 'launcher' });
    expect(lookOf('assault_squad')).toEqual({ kind: 'marked', marker: 'smg' });
    expect(lookOf('engineers')).toEqual({ kind: 'marked', marker: 'spade' });
    expect(lookOf('sniper_team')).toEqual({ kind: 'marked', marker: 'scope' });
    expect(lookOf('mortar_team')).toEqual({ kind: 'crew', marker: 'mortar' });
    expect(lookOf('at_gun').kind).toBe('vehicle');
    expect(lookOf('rifle_squad')).toEqual(PLAIN);
    expect(lookOf('forward_observer')).toEqual({ kind: 'marked', marker: 'binoculars' });
    expect(lookOf('militia')).toEqual(PLAIN);
  });

  it('draws the Humvee as a Humvee with a ring and the rocket truck as a truck with a rack', () => {
    const humvee = lookOf('humvee');
    const truck = lookOf('rocket_truck');
    expect(humvee.kind === 'vehicle' && [humvee.hull.kind, humvee.turret?.shape]).toEqual(['humvee', 'ring']);
    expect(truck.kind === 'vehicle' && [truck.hull.kind, truck.turret?.shape]).toEqual(['truck', 'rack']);
  });

  it('draws a unit it does not know as a plain dot', () => {
    expect(lookOf('hover_tank')).toEqual(PLAIN);
    expect(lookOf(undefined)).toEqual(PLAIN);
  });

  it('draws every vehicle in the content that has a look as a vehicle, and any other as a dot', () => {
    const vehicles = units.filter((u) => u.movement === 'vehicle');
    expect(vehicles.length).toBeGreaterThan(0);
    for (const u of vehicles) expect(['vehicle', 'dot']).toContain(lookOf(u.id).kind);
    expect(lookOf('apc').kind).toBe('vehicle');
    // The tank's gun is longer than the APC's autocannon.
    const barrel = (id: string) => {
      const look = lookOf(id);
      return look.kind === 'vehicle' ? (look.turret?.barrel ?? 0) : 0;
    };
    expect(barrel('tank')).toBeGreaterThan(barrel('apc'));
    // The tank has a chamfered hull and a wedge turret; the APC is a plain box with a round one.
    const hull = (id: string) => {
      const look = lookOf(id);
      return look.kind === 'vehicle' ? look.hull.kind : undefined;
    };
    expect(hull('tank')).toBe('chamfered');
    expect(hull('apc')).toBe('box');
    const turret = (id: string) => {
      const look = lookOf(id);
      return look.kind === 'vehicle' ? look.turret?.shape : undefined;
    };
    expect(turret('tank')).toBe('wedge');
    expect(turret('apc')).toBe('ring');
    // A vehicle without an entry still gets drawn: as a plain dot.
    expect(lookOf('new_apc')).toEqual(PLAIN);
  });

  it('gives each squad slot its unit look and body radius', () => {
    const catalog = [
      { id: 'mg_team', radius: 0.4 },
      { id: 'apc', radius: 1.5 },
    ] as CatalogUnit[];
    const squad = (index: number, unit: number): SquadView => ({
      ref: { index, version: 1 },
      side: Side.Attacker,
      unit,
      status: 'moving',
      centroid: { x: 0, y: 0 },
      target: { x: 0, y: 0 },
      alive: 1,
      suppression: 0,
      morale: 1,
      post: { kind: 'none' },
    });
    const bodies = bodiesBySlot([squad(3, 0), squad(0x10007, 1), squad(9, 5)], catalog);
    expect(bodies.get(3)).toEqual({ look: { kind: 'marked', marker: 'mg' }, radius: 0.4 });
    expect(bodies.get(7)?.look.kind).toBe('vehicle');
    expect(bodies.get(7)?.radius).toBe(1.5);
    // A unit index the catalog doesn't have: a plain dot with no body.
    expect(bodies.get(9)).toEqual({ look: PLAIN, radius: 0 });
  });
});
