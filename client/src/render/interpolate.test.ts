import { describe, expect, it } from 'vitest';
import { Side } from '../bridge/snapshot';
import { testSnapshot } from '../bridge/testSnapshots';
import { alphaAt, interpolate } from './interpolate';

describe('interpolate', () => {
  const snapshot = testSnapshot(3, [
    { prev: [0, 10], pos: [10, 20], side: Side.Defender },
    { prev: [5, 5], pos: [5, 5], side: Side.Attacker },
  ]);

  it.each([
    [0, [0, 10, 5, 5]],
    [0.5, [5, 15, 5, 5]],
    [1, [10, 20, 5, 5]],
  ])('at alpha %s', (alpha, expected) => {
    const out = new Float32Array(4);
    interpolate(snapshot, alpha, out);
    expect(Array.from(out)).toEqual(expected);
  });
});

describe('alphaAt', () => {
  it('goes from 0 to 1 over one tick and stays there', () => {
    expect(alphaAt(1000, 1000, 50)).toBe(0);
    expect(alphaAt(1025, 1000, 50)).toBe(0.5);
    expect(alphaAt(1050, 1000, 50)).toBe(1);
    expect(alphaAt(1200, 1000, 50)).toBe(1);
    expect(alphaAt(990, 1000, 50)).toBe(0);
  });
});
