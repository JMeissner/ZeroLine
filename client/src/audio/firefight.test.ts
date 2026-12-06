import { describe, expect, it } from 'vitest';
import { Firefight, groupShots, type ShotEvent } from './firefight';
import { testBank } from './testBank';

const bank = testBank();
const VIEW = { x: 0, y: 0, width: 400, height: 400 };
const shot = (x: number, weapon = 0, side: ShotEvent['side'] = 'defender'): ShotEvent => ({ from: { x, y: 200 }, weapon, side });

describe('shots', () => {
  it('group by weapon, side and cell of the screen, the loudest first', () => {
    const groups = groupShots([shot(10), shot(20), shot(30, 1), shot(40, 0, 'attacker'), shot(210), shot(205)], VIEW, bank.firefight, bank.space);
    expect(groups.map((g) => g.count).sort()).toEqual([1, 1, 2, 2]);
    // The cell in the middle of the screen is heard best.
    expect(groups[0]?.at.x).toBe(210);
  });

  it('feed a background loop that grows with them and fades without them', () => {
    const fire = new Firefight(bank.firefight, bank.space);
    const busy = groupShots(Array.from({ length: 20 }, (_, i) => shot(200 + i)), VIEW, bank.firefight, bank.space);
    let level = 0;
    for (let i = 0; i < 30; i++) level = fire.add(busy, 0.1, 1).gain;
    expect(level).toBeGreaterThan(0.9);
    for (let i = 0; i < 80; i++) level = fire.add([], 0.1, 1).gain;
    expect(level).toBeLessThan(0.05);
  });

  it('sound as busy at 4x as at 1x for the same fighting', () => {
    const at1 = new Firefight(bank.firefight, bank.space);
    const at4 = new Firefight(bank.firefight, bank.space);
    const some = groupShots([shot(200), shot(201)], VIEW, bank.firefight, bank.space);
    const four = groupShots(Array.from({ length: 8 }, (_, i) => shot(200 + i / 4)), VIEW, bank.firefight, bank.space);
    for (let i = 0; i < 40; i++) {
      at1.add(some, 0.1, 1);
      at4.add(four, 0.1, 4);
    }
    expect(at4.level().gain).toBeCloseTo(at1.level().gain, 2);
  });
});
