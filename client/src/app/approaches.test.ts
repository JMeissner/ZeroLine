import { describe, expect, it } from 'vitest';
import riverTownMap from '../../../content/maps/river-town.json';
import riverTown from '../../../content/missions/river-town.json';
import units from '../../../content/units.json';
import { decodeSectors } from '../bridge/mapGrid';
import type { MapDef, MissionSetup } from '../bridge/protocol';
import { APPROACH_SHORT_M, approachTip } from '../render/approach';
import { approaches } from './approaches';
import { prepIntel } from './prepIntelText';

const MAP = riverTownMap as unknown as MapDef;
const SETUP = riverTown as unknown as MissionSetup;
const SECTORS = decodeSectors(MAP);

describe('the approaches for River town', () => {
  const list = approaches(SETUP, MAP, SECTORS, units);

  it('come by the three roads of the first wave, armor on Main road', () => {
    expect(list.map((a) => a.label)).toEqual(['North road', 'Main road', 'Forest track']);
    expect(list.map((a) => a.armor)).toEqual([false, true, false]);
  });

  it('end on the east bank, outside the defender’s ground', () => {
    const ground = new Set(SETUP.territory.defender);
    for (const a of list) {
      const tip = approachTip(a.from, a.to);
      expect(Math.hypot(a.to.x - tip.x, a.to.y - tip.y)).toBeCloseTo(APPROACH_SHORT_M, 3);
      const cell = SECTORS.cells[Math.floor(tip.y / MAP.cellSize) * SECTORS.width + Math.floor(tip.x / MAP.cellSize)] ?? -1;
      expect(ground.has(MAP.sectors[cell]?.name ?? '')).toBe(false);
      expect(tip.x).toBeGreaterThan(a.to.x);
    }
  });

  it('never put the tip behind the tail', () => {
    expect(approachTip({ x: 0, y: 0 }, { x: 10, y: 0 })).toEqual({ x: 0, y: 0 });
    expect(approachTip({ x: 0, y: 0 }, { x: 100, y: 0 })).toEqual({ x: 76, y: 0 });
  });
});

describe('the prep intel', () => {
  it('tells the first wave in a line and a row per road', () => {
    const intel = prepIntel(SETUP, MAP, units);
    expect(intel?.summary).toBe('First wave: 29 squads and 4 armored vehicles from the east.');
    expect(intel?.roads).toEqual([
      { road: 'North road', what: 'Infantry', armor: false },
      { road: 'Main road', what: 'Infantry and armor', armor: true },
      { road: 'Forest track', what: 'Infantry', armor: false },
    ]);
  });

  it('has nothing for a mission without waves', () => {
    expect(prepIntel({ ...SETUP, attack: undefined } as unknown as MissionSetup, MAP, units)).toBeUndefined();
  });
});
