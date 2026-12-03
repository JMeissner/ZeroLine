import { describe, expect, it } from 'vitest';
import template from '../../../content/debug/test-play.json';
import { testMap } from '../bridge/testMaps';
import { type TestPlayTemplate, testPlayMission } from './testPlay';

const TEMPLATE = template as TestPlayTemplate;

describe('testPlayMission', () => {
  // Three sectors west to east; the entry is in the east one.
  const map = {
    ...testMap(['..........', '..........'], ['AAABBBBCCC', 'AAABBBBCCC']),
    entries: [{ name: 'East road', at: { x: 19, y: 1 } }],
  };

  it('gives the attacker the sectors its entries are in and the defender the rest', () => {
    const mission = testPlayMission(map, TEMPLATE);
    expect(mission.territory).toEqual({ defender: ['Sector A', 'Sector B'], attacker: ['Sector C'] });
    expect(mission.start).toEqual({ kind: 'prep', budget: 2000, deploy: ['Sector A', 'Sector B'], units: TEMPLATE.units, structures: TEMPLATE.structures });
    // The defender's home is its rally point farthest from the entry.
    expect(mission.home).toEqual({ defender: { x: 1, y: 1 }, attacker: { x: 19, y: 1 } });
  });

  it('sends every wave in at every entry', () => {
    const two = { ...map, entries: [...map.entries, { name: 'North track', at: { x: 13, y: 1 } }] };
    const mission = testPlayMission(two, TEMPLATE);
    const first = mission.attack?.waves[0]?.groups ?? [];
    expect(first.map((g) => g.from)).toEqual(['East road', 'East road', 'North track', 'North track']);
    expect(mission.attack?.waves).toHaveLength(TEMPLATE.waves.length);
  });

  it('leaves a one-sector map to the defender', () => {
    const one = { ...testMap(['....', '....']), entries: [{ name: 'Edge', at: { x: 7, y: 1 } }] };
    expect(testPlayMission(one, TEMPLATE).territory).toEqual({ defender: ['Sector A'], attacker: [] });
  });
});
