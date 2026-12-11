import { describe, expect, it } from 'vitest';
import { Side, type SquadView, type StructureView } from '../bridge/snapshot';
import { buildBars } from './building';

const squad = (status: SquadView['status'], target: { x: number; y: number }): SquadView => ({
  ref: { index: 1, version: 1 },
  side: Side.Defender,
  unit: 0,
  centroid: { x: 20, y: 30 },
  status,
  target,
  alive: 6,
  suppression: 0,
  morale: 1,
  post: { kind: 'none' },
});

// A trench site from (10, 10) to (13, 10), its first cell dug, the second 40 % done.
const SITE: StructureView = {
  ref: { index: 1, version: 1 },
  def: 3,
  side: Side.Defender,
  area: { x: 10, y: 10, width: 4, height: 1 },
  charges: 0,
  shape: { kind: 'line', from: { x: 10, y: 10 }, to: { x: 13, y: 10 }, first: 0, last: 3 },
  built: 1,
  progress: 0.4,
  asset: undefined,
  uses: [],
};

describe('the engineers’ bars', () => {
  it('shows one over a building squad, filled as far as the cell it digs', () => {
    // Cell (11, 10) is centred at (23, 21) m.
    expect(buildBars({ squads: [squad('building', { x: 23, y: 21 })], structures: [SITE] }, 2)).toEqual([{ at: { x: 20, y: 30 }, progress: 0.4 }]);
  });

  it('shows none for a squad that isn’t building, or one far from any site', () => {
    expect(buildBars({ squads: [squad('moving', { x: 23, y: 21 })], structures: [SITE] }, 2)).toEqual([]);
    expect(buildBars({ squads: [squad('building', { x: 80, y: 80 })], structures: [SITE] }, 2)).toEqual([]);
    expect(buildBars({ squads: [squad('building', { x: 23, y: 21 })], structures: [{ ...SITE, built: 4 }] }, 2)).toEqual([]);
  });
});
