import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { Side, type SquadView, type StructureView } from '../bridge/snapshot';
import { carrierAltitude, exposedSpans, knownThreats } from './airThreats';

/** A rifle squad (no AA), an AA team (1,500 m, up to 2,500 m), a SAM battery (1,000 m;
 * 5,000 m under a radar); an air search radar reaching 2,500 m; a bomber 600 m up flying the
 * air strike. */
const CATALOG = {
  units: [
    { id: 'rifle_squad', weapon: 0 },
    { id: 'aa_team', weapon: 1 },
    { id: 'sam_battery', weapon: 2 },
  ],
  weapons: [
    { id: 'rifle' },
    { id: 'manpad', air: { range: 1500, ceiling: 2500 } },
    { id: 'sam_long', air: { range: 1000, ceiling: 12000, cued: { range: 5000 } } },
  ],
  structures: [{ id: 'air_search_radar', radar: { range: 2500 } }],
  aircraft: [{ id: 'bomber_jet', altitude: 600 }],
  abilities: [{ id: 'air_strike', carrier: { aircraft: 0, count: 1 } }, { id: 'artillery_barrage' }],
} as unknown as Catalog;

const squad = (side: Side, unit: number, x: number, y: number) => ({ side, unit, centroid: { x, y } }) as SquadView;
const radar = (side: Side, built: number) =>
  ({ def: 0, side, area: { x: 0, y: 0, width: 2, height: 2 }, built }) as StructureView;

describe('the enemy AA an air ability flies into', () => {
  it('knows its aircraft’s altitude, and that a barrage has none', () => {
    expect(carrierAltitude(CATALOG, 0)).toBe(600);
    expect(carrierAltitude(CATALOG, 1)).toBeUndefined();
  });

  it('rings each enemy AA squad the player sees, out to where it reaches that altitude', () => {
    const squads = [squad(Side.Attacker, 1, 100, 100), squad(Side.Attacker, 0, 200, 200), squad(Side.Defender, 1, 300, 300)];
    const threats = knownThreats(squads, [], CATALOG, Side.Defender, 2, 600);
    expect(threats).toEqual([{ at: { x: 100, y: 100 }, radius: Math.sqrt(1500 ** 2 - 600 ** 2) }]);
    expect(knownThreats(squads, [], CATALOG, Side.Defender, 2, 3000)).toEqual([]);
  });

  it('rings a SAM battery to its far range only under a seen, standing enemy radar', () => {
    const sam = [squad(Side.Attacker, 2, 100, 0)];
    const alone = knownThreats(sam, [], CATALOG, Side.Defender, 2, 600);
    expect(alone[0]?.radius).toBeCloseTo(800);
    const cued = knownThreats(sam, [radar(Side.Attacker, 4)], CATALOG, Side.Defender, 2, 600);
    expect(cued[0]?.radius).toBeCloseTo(Math.sqrt(5000 ** 2 - 600 ** 2));
    expect(knownThreats(sam, [radar(Side.Attacker, 2)], CATALOG, Side.Defender, 2, 600)[0]?.radius, 'a site').toBeCloseTo(800);
    expect(knownThreats(sam, [radar(Side.Defender, 4)], CATALOG, Side.Defender, 2, 600)[0]?.radius, 'ours').toBeCloseTo(800);
  });

  it('marks the stretches of the way in inside a ring', () => {
    const path = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 100 },
    ];
    expect(exposedSpans(path, [])).toEqual([]);
    const spans = exposedSpans(path, [{ at: { x: 50, y: 0 }, radius: 10 }], 2);
    expect(spans).toHaveLength(1);
    expect(spans[0]![0]!.x).toBeCloseTo(40);
    expect(spans[0]!.at(-1)!.x).toBeCloseTo(60);
    // Two rings apart: two stretches, the second along the turn.
    const two = exposedSpans(path, [{ at: { x: 20, y: 0 }, radius: 5 }, { at: { x: 100, y: 60 }, radius: 10 }], 2);
    expect(two).toHaveLength(2);
    expect(two[1]!.every((p) => p.x === 100 && p.y >= 50 && p.y <= 70)).toBe(true);
  });
});
