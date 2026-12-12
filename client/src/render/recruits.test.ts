import { describe, expect, it } from 'vitest';
import type { PresentationEvent } from '../bridge/protocol';
import { Side, type SquadStatus } from '../bridge/snapshot';
import { type TestSquad, testSnapshot } from '../bridge/testSnapshots';
import { PULSE_MS, Recruits } from './recruits';

const REF = { index: 4, version: 1 };
const FROM = { x: 17, y: 41 };
const BOUGHT: PresentationEvent = { kind: 'squadRecruited', squad: REF, side: 'defender', unit: 0, at: FROM };

const seen = (status: SquadStatus, side: Side = Side.Defender, viewer: Side = Side.Defender) => {
  const squad: TestSquad = { ref: REF, side, unit: 0, status, centroid: [20, 40], target: [60, 40] };
  return testSnapshot(9, { viewer, squads: [squad] });
};

function recruits(): Recruits {
  const r = new Recruits();
  r.addEvents([{ tick: 8, events: [BOUGHT] }], 1000);
  return r;
}

describe('the squads bought in the assault', () => {
  it('draw their way from the base until they’re there', () => {
    const r = recruits();
    const way = [{ from: FROM, to: { x: 60, y: 40 }, side: Side.Defender }];
    expect(r.ways(seen('moving'))).toEqual(way);
    expect(r.ways(seen('inContact'))).toEqual(way);
    expect(r.ways(seen('holding'))).toEqual([]);
    // Once there, an order elsewhere is like any squad's.
    expect(r.ways(seen('moving'))).toEqual([]);
  });

  it('wait for one that hasn’t set off yet (a gun, on its first tick)', () => {
    const r = recruits();
    expect(r.ways(seen('holding'))).toEqual([]);
    expect(r.ways(seen('moving'))).toHaveLength(1);
  });

  it('end with the squad, and never show where the enemy’s go', () => {
    const r = recruits();
    expect(r.ways(testSnapshot(9, { viewer: Side.Defender }))).toEqual([]);
    expect(r.ways(seen('moving'))).toEqual([]);
    expect(recruits().ways(seen('unknown', Side.Attacker))).toEqual([]);
  });

  it('spread a ring where each appears, then nothing', () => {
    const r = recruits();
    expect(r.pulses(1000 + PULSE_MS / 2)).toEqual([{ ring: { at: FROM, side: Side.Defender, startMs: 1000 }, t: 0.5 }]);
    expect(r.pulses(1000 + PULSE_MS)).toEqual([]);
  });
});
