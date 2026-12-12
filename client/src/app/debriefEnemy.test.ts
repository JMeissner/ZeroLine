import { describe, expect, it } from 'vitest';
import type { MapDef, MissionResult } from '../bridge/protocol';
import { enemyStory } from './debriefEnemy';
import { timeline } from './debriefTimeline';

const MAP = {
  name: 'River town',
  sectors: [
    { key: 'A', name: 'Old town' },
    { key: 'B', name: 'North crossing' },
    { key: 'C', name: 'Mill quarter' },
  ],
} as unknown as MapDef;

const T = (s: number) => 600 + s * 20;

function result(moments: MissionResult['moments']): MissionResult {
  return {
    outcome: { kind: 'lost', reason: { kind: 'sectorLost', sector: 0 } },
    since: 600,
    at: T(700),
    held: 700,
    counts: {
      start: { defender: 100, attacker: 0 },
      arrived: 300,
      lost: 1,
      retaken: 0,
      bought: { defender: 0, attacker: 0 },
      strikes: { defender: 0, attacker: 0 },
      blown: 0,
    },
    moments,
  };
}

describe('how the enemy fought', () => {
  it('tells its opening, each switch and why and the pushes it moved in time order, then its failed pushes', () => {
    const r = result([
      { tick: T(0), moment: { kind: 'plays', tactic: 'probe', why: 'plan' } },
      { tick: T(120), moment: { kind: 'spent', sector: 1 } },
      { tick: T(153), moment: { kind: 'plays', tactic: 'siege', why: 'artillery' } },
      { tick: T(200), moment: { kind: 'spent', sector: 1 } },
      { tick: T(310), moment: { kind: 'shifted', from: 0, to: 2 } },
      { tick: T(400), moment: { kind: 'spent', sector: 0 } },
      { tick: T(420), moment: { kind: 'plays', tactic: 'feint', why: 'setbacks' } },
    ]);
    expect(enemyStory(r, MAP)).toEqual([
      'It opened with recon in force.',
      'At 2:33 it switched to a siege because its guns were ready.',
      'At 5:10 it moved a push from Old town to Mill quarter.',
      'At 7:00 it switched to a feint because its pushes had failed.',
      'Its pushes failed at North crossing twice and Old town.',
    ]);
    const switches = timeline(r, MAP, 'defender').filter((m) => m.label.startsWith('Switch'));
    expect(switches.map((m) => [m.time, m.label])).toEqual([
      ['2:33', 'Switch · Siege'],
      ['7:00', 'Switch · Feint'],
    ]);
  });

  it('tells one tactic as the whole battle, and nothing for scripted waves', () => {
    const one = result([
      { tick: T(0), moment: { kind: 'plays', tactic: 'mass', why: 'plan' } },
      { tick: T(90), moment: { kind: 'spent', sector: 0 } },
    ]);
    expect(enemyStory(one, MAP)).toEqual(['It fought with massed pushes throughout.', 'Its push failed at Old town.']);
    const habit = result([{ tick: T(0), moment: { kind: 'plays', tactic: 'siege', why: 'artillery' } }]);
    expect(enemyStory(habit, MAP)).toEqual(['It fought with a siege throughout because its guns were ready.']);
    expect(enemyStory(result([]), MAP)).toEqual([]);
  });
});
