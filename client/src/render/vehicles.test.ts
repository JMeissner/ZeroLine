import { describe, expect, it } from 'vitest';
import { bearingOf, headingOf, Side } from '../bridge/snapshot';
import { testSnapshot } from '../bridge/testSnapshots';
import { drawnDotMeters, MIN_DOT_METERS } from './agentPicture';
import { lookOf, PLAIN } from './unitLooks';
import { HULL_PX, vehiclePose } from './vehicles';

describe('vehicles', () => {
  const armor = lookOf('light_armor');
  if (armor.kind !== 'vehicle') throw new Error('light armor is drawn as a vehicle');

  it('turn the hull by the heading and the turret by the bearing, both from the snapshot', () => {
    const s = testSnapshot(1, [{ prev: [0, 0], pos: [0, 0], side: Side.Attacker, heading: 1, bearing: 2.5 }]);
    const facing = s.words[s.fields.facing] ?? 0;
    const pose = vehiclePose(facing, 1.5, armor.hull, armor.turret);
    expect(pose.hull.rotation).toBe(headingOf(facing));
    expect(pose.hull.rotation).toBeCloseTo(1, 3);
    expect(pose.turret?.rotation).toBe(bearingOf(facing));
    expect(pose.turret?.rotation).toBeCloseTo(2.5, 3);
  });

  it('size the hull from the body and put the turret on its axis', () => {
    const pose = vehiclePose(0, 1.5, armor.hull, armor.turret);
    // 3 m long.
    expect(HULL_PX * pose.hull.scale).toBeCloseTo(3);
    // Facing east (heading 0): the turret sits on the hull's long axis.
    expect(pose.turret?.y).toBeCloseTo(0);
    expect(Math.abs(pose.turret?.x ?? 99)).toBeLessThan(1.5);
    // A vehicle without a turret has none.
    expect(vehiclePose(0, 1.5, armor.hull, undefined).turret).toBeUndefined();
  });

  it('are not drawn as dots, while a vehicle without a look is a dot its own size', () => {
    expect(drawnDotMeters({ look: armor, radius: 1.5 })).toBe(0);
    expect(drawnDotMeters({ look: PLAIN, radius: 1.5 })).toBe(3);
    expect(drawnDotMeters({ look: PLAIN, radius: 0.4 })).toBe(MIN_DOT_METERS);
  });
});
