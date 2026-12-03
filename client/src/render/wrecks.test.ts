import { describe, expect, it } from 'vitest';
import type { CatalogUnit, PresentationEvent } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { leavesWreck, wrecksOf } from './wrecks';

const units = [{ id: 'rifle_squad' }, { id: 'light_armor' }, { id: 'new_apc' }] as CatalogUnit[];

const killed = (unit: number, side: 'defender' | 'attacker', heading: number): PresentationEvent => ({
  kind: 'killed',
  at: { x: 10, y: 20 },
  heading,
  unit,
  side,
  by: { kind: 'weapon', weapon: 0 },
});

describe('wrecks', () => {
  it('are left by vehicles drawn as vehicles, not by soldiers or a vehicle without a look', () => {
    expect(leavesWreck(units, 0)).toBe(false);
    expect(leavesWreck(units, 1)).toBe(true);
    expect(leavesWreck(units, 2)).toBe(false);
    expect(leavesWreck(units, 9)).toBe(false);
  });

  it('lie where the vehicle died, facing the way it faced, in its side', () => {
    const events = [
      { tick: 3, events: [killed(0, 'attacker', 0), killed(1, 'attacker', 2.5)] },
      { tick: 4, events: [killed(1, 'defender', -1)] },
    ];
    expect(wrecksOf(events, units)).toEqual([
      { at: { x: 10, y: 20 }, heading: 2.5, side: Side.Attacker, unit: 1 },
      { at: { x: 10, y: 20 }, heading: -1, side: Side.Defender, unit: 1 },
    ]);
  });
});
