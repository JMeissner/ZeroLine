import { describe, expect, it } from 'vitest';
import { Side, type SquadPost, type SquadView } from '../bridge/snapshot';
import { SYMBOL_GAP, SYMBOL_H, SYMBOL_W, symbolAlpha, symbolStacks, symbolsOn } from './symbols';

const NONE: SquadPost = { kind: 'none' };

function squad(index: number, unit: number, x: number, y: number, post: SquadPost = NONE, side: Side = Side.Defender): SquadView {
  const at = { x, y };
  return {
    ref: { index, version: 1 },
    side,
    unit,
    centroid: at,
    status: 'holding',
    target: at,
    alive: 4,
    suppression: 0,
    morale: 1,
    post,
  };
}

const ZONE: SquadPost = { kind: 'zone', index: 3 };
const HOUSE: SquadPost = { kind: 'building', building: 2 };

describe('symbolStacks', () => {
  it('groups own squads by the zone or building they hold, one entry per unit type in catalog order', () => {
    const stacks = symbolStacks(
      [squad(1, 2, 10, 10, ZONE), squad(2, 0, 30, 10, ZONE), squad(3, 2, 20, 40, ZONE), squad(4, 0, 300, 300, HOUSE)],
      2,
      Side.Defender,
    );
    expect(stacks).toHaveLength(2);
    const [zone, house] = stacks;
    expect(zone?.own).toBe(true);
    expect(zone?.anchor).toEqual({ x: 20, y: 20 });
    expect(zone?.entries.map((e) => [e.unit, e.squads.map((r) => r.index)])).toEqual([
      [0, [2]],
      [2, [1, 3]],
    ]);
    expect(house?.entries.map((e) => e.squads.length)).toEqual([1]);
  });

  it('stacks the boxes downward, centered on the anchor', () => {
    const [stack] = symbolStacks([squad(1, 0, 0, 0, ZONE), squad(2, 1, 0, 0, ZONE), squad(3, 2, 0, 0, ZONE)], 2, Side.Defender);
    const height = 3 * SYMBOL_H + 2 * SYMBOL_GAP;
    expect(stack?.entries.map((e) => e.box)).toEqual([0, 1, 2].map((i) => ({ dx: -SYMBOL_W / 2, dy: -height / 2 + i * (SYMBOL_H + SYMBOL_GAP), width: SYMBOL_W, height: SYMBOL_H })));
  });

  it('clusters loose and enemy squads by screen distance, per side', () => {
    // At 2 px/m, 24 px is 12 m.
    const stacks = symbolStacks(
      [
        squad(1, 0, 0, 0),
        squad(2, 0, 10, 0),
        squad(3, 0, 30, 0),
        squad(4, 1, 5, 0, NONE, Side.Attacker),
        squad(5, 1, 8, 0, NONE, Side.Attacker),
      ],
      2,
      Side.Defender,
    );
    expect(stacks.map((s) => [s.own, s.entries.flatMap((e) => e.squads.map((r) => r.index))])).toEqual([
      [true, [1, 2]],
      [true, [3]],
      [false, [4, 5]],
    ]);
    // Zoomed out further, 30 m is close.
    expect(symbolStacks([squad(1, 0, 0, 0), squad(3, 0, 30, 0)], 0.5, Side.Defender)).toHaveLength(1);
  });

  it('reads the debug view as the defender’s', () => {
    const stacks = symbolStacks([squad(1, 0, 0, 0, ZONE, Side.Attacker), squad(2, 0, 0, 0, ZONE)], 2, 'all');
    expect(stacks.map((s) => s.own)).toEqual([true, false]);
  });
});

describe('symbolsOn and symbolAlpha', () => {
  it('shows symbols below 4 px/m, fading between 3.6 and 4.4', () => {
    expect(symbolsOn(2.5)).toBe(true);
    expect(symbolsOn(4)).toBe(false);
    expect(symbolAlpha(2.5)).toBe(1);
    expect(symbolAlpha(3.6)).toBeCloseTo(1);
    expect(symbolAlpha(4)).toBeCloseTo(0.5);
    expect(symbolAlpha(4.4)).toBeCloseTo(0);
    expect(symbolAlpha(8)).toBe(0);
  });
});
