import { describe, expect, it } from 'vitest';
import { Side, type SquadPost, type SquadView } from '../bridge/snapshot';
import { ECHELON_H, echelonOf, SYMBOL_GAP, SYMBOL_H, SYMBOL_W, symbolAlpha, symbolStacks, symbolsOn } from './symbols';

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

  it('stacks the boxes downward, centered on the anchor, each frame under room for its echelon', () => {
    const [stack] = symbolStacks([squad(1, 0, 0, 0, ZONE), squad(2, 1, 0, 0, ZONE), squad(3, 2, 0, 0, ZONE)], 2, Side.Defender);
    const pitch = ECHELON_H + SYMBOL_H + SYMBOL_GAP;
    const height = 3 * pitch - SYMBOL_GAP;
    expect(stack?.entries.map((e) => e.box)).toEqual(
      [0, 1, 2].map((i) => ({ dx: -SYMBOL_W / 2, dy: -height / 2 + i * pitch + ECHELON_H, width: SYMBOL_W, height: SYMBOL_H })),
    );
  });

  it('merges stacks of a side that would overlap on screen, keeping store order', () => {
    // Two posts 10 m apart: 20 px at 2 px/m, closer than a symbol is wide.
    const OTHER: SquadPost = { kind: 'zone', index: 4 };
    const near = symbolStacks([squad(1, 0, 0, 0, ZONE), squad(2, 0, 10, 0, OTHER), squad(3, 0, 5, 0, ZONE)], 2, Side.Defender);
    expect(near.map((s) => s.entries.map((e) => e.squads.map((r) => r.index)))).toEqual([[[1, 2, 3]]]);
    expect(near[0]?.anchor).toEqual({ x: 5, y: 0 });
    // Zoomed in to 3.5 px/m, 35 px apart: they stay apart.
    expect(symbolStacks([squad(1, 0, 0, 0, ZONE), squad(2, 0, 10, 0, OTHER)], 3.5, Side.Defender)).toHaveLength(2);
    // A tall stack reaches further down than a single symbol.
    const tall = [squad(1, 0, 0, 0, ZONE), squad(2, 1, 0, 0, ZONE), squad(3, 2, 0, 0, ZONE)];
    expect(symbolStacks([...tall, squad(4, 0, 0, 20, OTHER)], 2, Side.Defender)).toHaveLength(1);
    expect(symbolStacks([...tall, squad(4, 0, 0, 40, OTHER)], 2, Side.Defender)).toHaveLength(2);
    // Never across sides.
    expect(symbolStacks([squad(1, 0, 0, 0, ZONE), squad(2, 0, 0, 0, NONE, Side.Attacker)], 2, Side.Defender)).toHaveLength(2);
  });

  it('clusters loose and enemy squads by screen distance, per side', () => {
    // At 2 px/m, a symbol's 26 px is 13 m.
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

describe('echelonOf', () => {
  it('shows a dot per squad up to three, then a company, then from ten a battalion', () => {
    expect([1, 2, 3, 4, 9, 10, 30].map(echelonOf)).toEqual(['squad', 'section', 'platoon', 'company', 'company', 'battalion', 'battalion']);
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
