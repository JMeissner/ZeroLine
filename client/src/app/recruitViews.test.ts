import { describe, expect, it } from 'vitest';
import type { Catalog } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { type TestSquad, type TestStructure, type TestWorld, testSnapshot } from '../bridge/testSnapshots';
import type { PaletteItem } from '../state/store';
import { recruitItems } from './recruitViews';

const CATALOG = {
  units: [{ recruitCooldown: 10 }, { recruitCooldown: 60 }],
  structures: [{ id: 'sandbags' }, { id: 'command_post', base: 'command' }],
  mission: { player: 'defender', maxSquads: 3 },
} as unknown as Catalog;
const item = (index: number, name: string, cost: number): PaletteItem => ({ index, id: name, name, cost, price: String(cost), soldiers: 1, shape: 'squad', card: { role: '', stats: [], strong: [], weak: [] } });
const UNITS = [item(0, 'Rifle squad', 85), { ...item(1, 'Tank', 400), limit: { most: 2, have: 0 } }];
const post = (side: Side): TestStructure => ({ ref: { index: 1, version: 1 }, def: 1, side, area: { x: 0, y: 0, width: 4, height: 4 }, charges: 0, shape: { kind: 'piece' }, built: 16, progress: 0 });
const squad = (index: number): TestSquad => ({ ref: { index, version: 1 }, side: Side.Defender, unit: 0, status: 'holding', centroid: [1, 1] });

const items = (world: TestWorld, tanks = 0) =>
  recruitItems(
    UNITS,
    testSnapshot(1, {
      viewer: Side.Defender,
      supplies: { left: 500 },
      structures: [post(Side.Defender)],
      recruits: [{ unit: 0, readyInTicks: 45, standing: 1 }, { unit: 1, readyInTicks: 0, standing: tanks }],
      ...world,
    }),
    CATALOG,
  );

describe('the units to recruit', () => {
  it('count their cooldown down in seconds, and their limit by what stands', () => {
    const [rifles, tank] = items({}, 1);
    expect(rifles).toMatchObject({ name: 'Rifle squad', readySeconds: 3, cooldown: 10, blocked: undefined });
    expect(tank).toMatchObject({ readySeconds: 0, limit: { most: 2, have: 1 }, blocked: undefined });
  });

  it('say what blocks them, in the sim’s words and order', () => {
    const why = (world: TestWorld, tanks = 0) => items(world, tanks).map((i) => i.blocked);
    expect(why({ structures: [post(Side.Attacker)] })).toEqual(['No command post', 'No command post']);
    expect(why({}, 2)).toEqual([undefined, 'Tank limit reached (2)']);
    expect(why({ squads: [squad(1), squad(2), squad(3)] })).toEqual(['At most 3 squads at once', 'At most 3 squads at once']);
    expect(why({ supplies: { left: 100 } })).toEqual([undefined, 'Not enough Supplies: needs 400, 100 left']);
  });
});
