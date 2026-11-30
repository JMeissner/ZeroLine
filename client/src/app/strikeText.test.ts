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
  ],
} as Catalog;

describe('strikeText', () => {
  it('names the strike and the sector under its point', () => {
    expect(strikeText(0, { x: 5, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy artillery on Old town');
    expect(strikeText(2, { x: 1, y: 3 }, CATALOG, MAP, SECTORS)).toBe('Enemy air strike on East suburb');
    expect(strikeText(1, { x: 1, y: 3 }, CATALOG, MAP, SECTORS)).toBe('Enemy drone over East suburb');
    expect(strikeText(0, { x: 50, y: 1 }, CATALOG, MAP, SECTORS)).toBe('Enemy artillery on the field');
  });

  it('finds the sector under a point, if it is on the map', () => {
    expect(sectorAt(SECTORS, 2, { x: 3.9, y: 0 })).toBe(0);
    expect(sectorAt(SECTORS, 2, { x: 4, y: 0 })).toBe(1);
    expect(sectorAt(SECTORS, 2, { x: -1, y: 0 })).toBeUndefined();
  });
});
