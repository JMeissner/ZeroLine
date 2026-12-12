import { describe, expect, it } from 'vitest';
import type { TickEvents } from '../bridge/protocol';
import { chutePose, Chutes } from './chutes';

const POINTS = [
  { x: 90, y: 100 },
  { x: 110, y: 100 },
  { x: 100, y: 120 },
];
const jump = (tick: number): TickEvents => ({ tick, events: [{ kind: 'jumped', side: 'attacker', from: { x: 100, y: 100 }, at: { x: 100, y: 105 }, points: POINTS, seconds: 7 }] });

describe('paratroopers coming down', () => {
  it('jump one after another and land together on their spots, when the sim lands them', () => {
    const chutes = new Chutes();
    // The jump's step ended at the snapshot's tick: it starts now. 7 s at 50 ms a tick.
    chutes.add([jump(40)], 41, 50, 1000);
    expect(chutes.chutes.map((c) => c.to)).toEqual(POINTS);
    expect(chutes.chutes.every((c) => c.side === 1 && c.landMs === 8000)).toBe(true);
    const [first, , last] = chutes.chutes;
    expect(chutePose(first!, 1000)).toEqual({ at: { x: 100, y: 100 }, height: 1, open: 0 });
    expect(chutePose(last!, 1000), 'still aboard').toBeUndefined();
    const low = chutePose(last!, 7999)!;
    expect(low.height).toBeLessThan(0.01);
    expect(Math.hypot(low.at.x - 100, low.at.y - 120)).toBeLessThan(0.1);
    expect(low.open).toBe(1);
    chutes.expire(7999);
    expect(chutes.chutes).toHaveLength(3);
    chutes.expire(8000);
    expect(chutes.chutes).toHaveLength(0);
  });

  it('come down faster at fast-forward', () => {
    const chutes = new Chutes();
    chutes.add([jump(40)], 41, 12.5, 0);
    expect(chutes.chutes[0]?.landMs).toBe(1750);
  });
});
