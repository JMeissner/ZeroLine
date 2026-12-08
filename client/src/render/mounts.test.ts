import { describe, expect, it } from 'vitest';
import { MOUNT_M, mortarParts, SETTING_UP_ALPHA } from './mounts';

describe('a mortar on the ground', () => {
  it('stands ahead of its gunner, its tube pointing where it fires, faint and short while it is set up', () => {
    expect(mortarParts({ x: 10, y: 10 }, 0, 'none')).toBeUndefined();
    const up = mortarParts({ x: 10, y: 10 }, 0, 'setUp');
    expect(up?.plate.center).toEqual({ x: 10 + MOUNT_M.ahead, y: 10 });
    expect(up?.tube.to.x).toBeCloseTo(10 + MOUNT_M.ahead + MOUNT_M.tube);
    expect(up?.alpha).toBe(1);
    // Its bipod spreads to either side of the tube.
    expect(up?.legs.map((l) => Math.sign(l.to.y - 10))).toEqual([1, -1]);
    const setting = mortarParts({ x: 10, y: 10 }, Math.PI / 2, 'settingUp');
    expect(setting?.plate.center.y).toBeCloseTo(10 + MOUNT_M.ahead);
    expect(setting?.tube.to.y).toBeCloseTo(10 + MOUNT_M.ahead + MOUNT_M.tube / 2);
    expect(setting?.alpha).toBe(SETTING_UP_ALPHA);
  });
});
