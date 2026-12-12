import { describe, expect, it } from 'vitest';
import { decodeSectors } from '../bridge/mapGrid';
import type { Catalog, MapDef } from '../bridge/protocol';
import { testMap } from '../bridge/testMaps';
import { sectorAt, strikeText } from './strikeText';

const MAP: MapDef = {
  ...testMap(['....', '....'], ['AABB', 'AABB']),
  sectors: [
    { key: 'A', name: 'East suburb' },
    { key: 'B', name: 'Old town' },
  ],
};
const SECTORS = decodeSectors(MAP);
const CATALOG = {
  abilities: [
    { id: 'artillery_barrage', name: 'Artillery barrage', cost: 3, cooldown: 45, target: { kind: 'area', radius: 25 }, look: 'shells', warning: 8 },
    { id: 'recon_drone', name: 'Recon drone', cost: 2, cooldown: 30, target: { kind: 'area', radius: 60 }, look: 'drone', warning: 4 },
    { id: 'air_strike', name: 'Air strike', cost: 5, cooldown: 90, target: { kind: 'line', length: 100, width: 10 }, look: 'bombs', warning: 6 },
    { id: 'rocket_strike', name: 'Rocket strike', cost: 0, cooldown: 60, target: { kind: 'area', radius: 40 }, look: 'rockets', warning: 1 },
    { id: 'cruise_missile', name: 'Cruise missile', cost: 0, cooldown: 45, target: { kind: 'area', radius: 10 }, look: 'missile', warning: 0 },
    { id: 'fighter_cover', name: 'Fighter cover', cost: 0, cooldown: 120, target: { kind: 'area', radius: 300 }, look: 'fighters', warning: 0 },
    { id: 'armor_radar_sweep', name: 'Armor radar sweep', cost: 0, cooldown: 45, target: { kind: 'area', radius: 500 }, look: 'sweep', warning: 1 },
    { id: 'airlift', name: 'Airlift', cost: 0, cooldown: 60, target: { kind: 'lift', radius: 30 }, look: 'airlift', warning: 4 },
    { id: 'gunship', name: 'Gunship', cost: 0, cooldown: 120, target: { kind: 'area', radius: 120 }, look: 'gunship', warning: 0 },
  ],
} as Catalog;

describe('strikeText', () => {
  it('names the strike and the sector under its point', () => {
    expect(strikeText(0, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy artillery on Old town');
    expect(strikeText(2, { x: 1, y: 3 }, CATALOG, MAP, SECTORS)).toBe('Enemy air strike on East suburb');
    expect(strikeText(1, { x: 1, y: 3 }, CATALOG, MAP, SECTORS)).toBe('Enemy drone over East suburb');
    expect(strikeText(3, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy rocket strike on Old town');
    expect(strikeText(4, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy cruise missile on Old town');
    expect(strikeText(0, { x: 50, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy artillery on the field');
    expect(strikeText(5, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy fighters over Old town');
    expect(strikeText(6, { x: 1, y: 3 }, CATALOG, MAP, SECTORS)).toBe('Enemy radar sweep over East suburb');
    expect(strikeText(7, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy airlift to Old town');
    expect(strikeText(8, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy gunship over Old town');
  });

  it('finds the sector under a point, if it is on the map', () => {
    expect(sectorAt(SECTORS, 2, { x: 3.9, y: 0 })).toBe(0);
    expect(sectorAt(SECTORS, 2, { x: 4, y: 0 })).toBe(1);
    expect(sectorAt(SECTORS, 2, { x: -1, y: 0 })).toBeUndefined();
  });
});
