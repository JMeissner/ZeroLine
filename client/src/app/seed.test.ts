import { describe, expect, it } from 'vitest';
import { pinnedSeed, randomSeed, seeds } from './seed';

describe('battle seeds', () => {
  it('pins a whole number that fits in 32 bits', () => {
    expect(pinnedSeed('42')).toBe(42n);
    expect(pinnedSeed('0')).toBe(0n);
    expect(pinnedSeed('4294967295')).toBe(4294967295n);
  });

  it('ignores anything else', () => {
    expect(pinnedSeed(null)).toBeUndefined();
    expect(pinnedSeed('')).toBeUndefined();
    expect(pinnedSeed('-1')).toBeUndefined();
    expect(pinnedSeed('4.2')).toBeUndefined();
    expect(pinnedSeed('abc')).toBeUndefined();
    expect(pinnedSeed('4294967296')).toBeUndefined();
  });

  it('draws a fresh seed for each battle unless pinned', () => {
    let n = 0n;
    const next = seeds(undefined, () => (n += 1n));
    expect([next(), next(), next()]).toEqual([1n, 2n, 3n]);
    const pinned = seeds(42n, () => 7n);
    expect([pinned(), pinned()]).toEqual([42n, 42n]);
  });

  it('random seeds fit in 32 bits', () => {
    for (let i = 0; i < 20; i++) {
      const seed = randomSeed();
      expect(seed >= 0n && seed <= 0xffff_ffffn).toBe(true);
    }
  });
});
