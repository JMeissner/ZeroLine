import { describe, expect, it } from 'vitest';
import { nearestEntry, pathLength, planePath, poseAlong, TURN_RADIUS_M, wayIn } from './planePath';

/** The smallest turn between two headings, rad. */
const turn = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));

describe("an air strike's way in", () => {
  const from = { x: 500, y: 300 };
  const to = { x: 600, y: 300 };

  it('starts at the entry and ends lined up on the run', () => {
    const path = planePath({ x: 0, y: 0 }, from, to, 240);
    expect(path[0]).toEqual({ x: 0, y: 0 });
    expect(path.slice(-3)).toEqual([{ x: 260, y: 300 }, from, to]);
  });

  it('turns round a circle without a corner, on whichever side the entry is', () => {
    for (const entry of [
      { x: 0, y: 0 },
      { x: 0, y: 700 },
      { x: 900, y: 0 },
      { x: 260, y: 290 },
    ]) {
      const path = planePath(entry, from, to, 240);
      const upTo = path.length - 2;
      const length = pathLength(path, upTo);
      let last = poseAlong(path, 0, upTo);
      for (let d = 2; d <= length; d += 2) {
        const pose = poseAlong(path, d, upTo);
        expect(turn(pose.heading, last.heading)).toBeLessThan(0.1);
        last = pose;
      }
      expect(last.heading).toBeCloseTo(0);
    }
  });

  it('turns no tighter than it must', () => {
    const path = planePath({ x: 0, y: 0 }, from, to, 240);
    // Its turn's points lie on a circle of the turn's radius tangent to the run's line.
    const center = { x: 260, y: 300 - TURN_RADIUS_M };
    for (const p of path.slice(1, -3)) expect(Math.hypot(p.x - center.x, p.y - center.y)).toBeCloseTo(TURN_RADIUS_M);
  });

  it('flies from the nearest air entry', () => {
    expect(nearestEntry([{ x: 0, y: 0 }, { x: 400, y: 300 }], from)).toEqual({ x: 400, y: 300 });
    expect(nearestEntry([], from)).toBeUndefined();
  });
});

describe('the way in onto a point (plan M20)', () => {
  const entry = { x: 0, y: 100 };
  const at = { x: 400, y: 100 };

  it('a plane flies straight on over the point, the way it came', () => {
    const path = wayIn(entry, { point: at }, 120, false);
    expect(path[0]).toEqual(entry);
    expect(path.slice(-2)).toEqual([at, { x: 500, y: 100 }]);
  });

  it('a missile flies straight onto it', () => {
    expect(wayIn(entry, { point: at }, 0, true)).toEqual([entry, at]);
  });

  it('a line strike is the plane path onto its run', () => {
    const run = { from: at, to: { x: 400, y: 200 } };
    expect(wayIn(entry, { run }, 120, false)).toEqual(planePath(entry, run.from, run.to, 120));
  });
});
