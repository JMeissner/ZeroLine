import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { type TestStructure, type TestWorld, testSnapshot } from '../bridge/testSnapshots';
import { coverage } from './coverage';
import { type Marks, NO_MARKS } from './Layer';

/** An AA team (1,500 m into the air), a SAM battery (1,000 m; 5,000 m under a radar); an
 * air search radar reaching 2,500 m. */
const CATALOG = {
  units: [
    { id: 'aa_team', sight: 150, weapon: 0, mobility: { kind: 'mobile' } },
    { id: 'sam_battery', sight: 160, weapon: 1, mobility: { kind: 'emplaced', arc: 360, shield: 0.3 } },
  ],
  weapons: [
    { id: 'manpad', range: 100, trajectory: { kind: 'direct' }, air: { range: 1500, ceiling: 2500 } },
    { id: 'sam_long', range: 100, trajectory: { kind: 'direct' }, air: { range: 1000, ceiling: 12000, cued: { range: 5000 } } },
  ],
  abilities: [],
  structures: [{ id: 'air_search_radar', radar: { range: 2500 } }],
} as unknown as Catalog;

const squad = (index: number, unit: number, x: number, y: number) => ({
  ref: { index, version: 1 },
  side: Side.Defender,
  unit,
  status: 'holding' as const,
  centroid: [x, y] as [number, number],
});

/** The defender's air search radar, its middle at (22, 42) m; `built` of its 4 cells. */
const radar = (built: number): TestStructure => ({
  ref: { index: 7, version: 1 },
  def: 0,
  side: Side.Defender,
  area: { x: 10, y: 20, width: 2, height: 2 },
  charges: 0,
  shape: { kind: 'piece' },
  built,
  progress: 0,
});

const world = (structures: TestStructure[]): TestWorld => ({
  viewer: Side.Defender,
  phase: 'prep',
  squads: [squad(1, 0, 10, 10), squad(2, 1, 50, 50)],
  agents: [],
  structures,
});

const air = (list: ReturnType<typeof coverage>) => list.filter((c) => c.kind === 'air' || c.kind === 'radar');

describe('the reach layer’s rings into the air', () => {
  it('rings each AA squad’s reach into the air, a SAM battery’s short without a radar', () => {
    expect(air(coverage(testSnapshot(1, world([])), NO_MARKS, CATALOG, 2))).toEqual([
      { kind: 'air', center: { x: 10, y: 10 }, range: 1500, cued: false, emphasis: 'faint' },
      { kind: 'air', center: { x: 50, y: 50 }, range: 1000, cued: false, emphasis: 'faint' },
    ]);
  });

  it('rings a standing radar’s range, and the SAM battery’s far range under it', () => {
    expect(air(coverage(testSnapshot(1, world([radar(4)])), NO_MARKS, CATALOG, 2))).toEqual([
      { kind: 'air', center: { x: 10, y: 10 }, range: 1500, cued: false, emphasis: 'faint' },
      { kind: 'air', center: { x: 50, y: 50 }, range: 5000, cued: true, emphasis: 'faint' },
      { kind: 'radar', center: { x: 22, y: 42 }, range: 2500, emphasis: 'faint' },
    ]);
    // A site still being built cues nothing.
    const site = air(coverage(testSnapshot(1, world([radar(2)])), NO_MARKS, CATALOG, 2));
    expect(site.find((c) => c.kind === 'air' && c.cued)).toBeUndefined();
  });

  it('rings a radar or SAM battery where it would stand', () => {
    const placing = (p: Marks['placing']) => coverage(testSnapshot(1, world([radar(4)])), { ...NO_MARKS, placing: p }, CATALOG, 2).at(-1);
    expect(placing({ kind: 'structure', structure: 0, at: { x: 5, y: 5 } })).toEqual({ kind: 'radar', center: { x: 5, y: 5 }, range: 2500, emphasis: 'firm' });
    expect(placing({ kind: 'unit', unit: 1, at: { x: 5, y: 5 }, toward: undefined })).toMatchObject({ kind: 'air', range: 5000, cued: true });
    expect(placing({ kind: 'unit', unit: 1, at: { x: 4000, y: 5 }, toward: undefined })).toMatchObject({ kind: 'air', range: 1000, cued: false });
  });
});
