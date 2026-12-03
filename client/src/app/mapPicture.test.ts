import { describe, expect, it } from 'vitest';
import { decodeSectors } from '../bridge/mapGrid';
import { Side, type SquadView } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { MOMENTUM_CAP, MomentumHistory } from './momentumHistory';
import { sectorPaths } from './mapPicture';
import { SquadNames } from './squadNames';

describe('the sector paths', () => {
  it('merge each row’s runs', () => {
    const grid = decodeSectors(testMap(['....', '....'], ['AABB', 'ABBB']));
    expect(sectorPaths(grid, 2)).toEqual(['M0 0h2v1h-2zM0 1h1v1h-1z', 'M2 0h2v1h-2zM1 1h3v1h-3z']);
  });
});

const squad = (index: number, unit: number, side: Side = Side.Defender): SquadView => ({
  ref: { index, version: 1 },
  side,
  unit,
  centroid: { x: 0, y: 0 },
  status: 'holding',
  target: { x: 0, y: 0 },
  alive: 10,
  suppression: 0,
  morale: 1,
  post: { kind: 'none' },
});

describe('the squad names', () => {
  it('number the player’s squads per unit in the order they were bought, stable across snapshots', () => {
    const names = new SquadNames();
    names.update([squad(3, 0), squad(1, 0), squad(2, 1)], Side.Defender);
    expect(names.name({ index: 1, version: 1 }, 'Rifle squad')).toBe('Rifle squad 1');
    expect(names.name({ index: 3, version: 1 }, 'Rifle squad')).toBe('Rifle squad 2');
    expect(names.name({ index: 2, version: 1 }, 'MG team')).toBe('MG team 1');
    // Squad 1 is gone; a new one is bought: the others keep their numbers.
    names.update([squad(3, 0), squad(2, 1), squad(7, 0)], Side.Defender);
    expect(names.name({ index: 3, version: 1 }, 'Rifle squad')).toBe('Rifle squad 2');
    expect(names.name({ index: 7, version: 1 }, 'Rifle squad')).toBe('Rifle squad 3');
  });

  it('leave the enemy’s squads unnumbered', () => {
    const names = new SquadNames();
    names.update([squad(9, 0, Side.Attacker)], Side.Defender);
    expect(names.name({ index: 9, version: 1 }, 'Rifle squad')).toBe('Rifle squad');
  });
});

describe('the momentum history', () => {
  it('keeps one sample per game second, filling seconds a snapshot skipped', () => {
    const history = new MomentumHistory();
    history.add(0, 0);
    history.add(0.5, 0.1);
    history.add(3, 0.3);
    expect(history.values()).toEqual([0, 0.3, 0.3, 0.3]);
  });

  it('stops at an hour', () => {
    const history = new MomentumHistory();
    history.add(5000, 1);
    expect(history.values()).toHaveLength(MOMENTUM_CAP);
  });
});
