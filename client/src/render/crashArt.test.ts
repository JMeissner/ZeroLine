import { describe, expect, it } from 'vitest';
import { CRASH_VARIANTS, type CrashLook, crashLookOf, crashShape, crashVariant } from './crashArt';

/** Every point of a wreck's pieces. */
function points(look: CrashLook, variant: number): [number, number][] {
  return crashShape(look, variant).pieces.flatMap((p) => p.poly.flatMap((v, i) => (i % 2 === 0 ? [[v, p.poly[i + 1]!] as [number, number]] : [])));
}

describe('a broken crash wreck', () => {
  it('lies inside its texture’s frame (its box and a tenth round it) in every variant', () => {
    for (const look of ['bomber', 'drone', 'helicopter'] as const) {
      const { box } = crashShape(look, 0);
      for (let v = 0; v < CRASH_VARIANTS; v++) {
        for (const [x, y] of points(look, v)) {
          expect(x, `${look} ${v}`).toBeGreaterThanOrEqual(-0.1 * box);
          expect(x, `${look} ${v}`).toBeLessThanOrEqual(1.1 * box);
          expect(y, `${look} ${v}`).toBeGreaterThanOrEqual(-0.1 * box);
          expect(y, `${look} ${v}`).toBeLessThanOrEqual(1.1 * box);
        }
      }
    }
  });

  it('has pieces lying off it: the bomber’s wing, a wheel and a shard; the drone’s wing and tail', () => {
    const bomber = crashShape('bomber', 0).pieces;
    expect(bomber.filter((p) => p.dark)).toHaveLength(2);
    expect(bomber.length).toBeGreaterThanOrEqual(10);
    expect(crashShape('drone', 0).pieces).toHaveLength(4);
  });

  it('lies differently in each variant, the second the first mirrored', () => {
    for (const look of ['bomber', 'drone', 'helicopter'] as const) {
      const { box } = crashShape(look, 0);
      const [a, b, c] = [points(look, 0), points(look, 1), points(look, 2)];
      expect(b).toEqual(a.map(([x, y]) => [x, box - y]));
      expect(c).not.toEqual(a);
      expect(c).not.toEqual(b);
    }
  });

  it('picks the same variant for the same spot, and each variant somewhere', () => {
    expect(crashVariant({ x: 120.4, y: 80.9 })).toBe(crashVariant({ x: 120.1, y: 80.2 }));
    const seen = new Set<number>();
    for (let x = 0; x < 50; x++) seen.add(crashVariant({ x: x * 7, y: 13 }));
    expect([...seen].sort()).toEqual([0, 1, 2]);
  });
});

describe('which wreck a crash leaves', () => {
  it('a jet’s for the bomber and the attack jet, a drone’s for the drone, none for a missile', () => {
    expect(crashLookOf('bomber')).toBe('bomber');
    expect(crashLookOf('attack')).toBe('bomber');
    expect(crashLookOf('drone')).toBe('drone');
    expect(crashLookOf('missile')).toBeUndefined();
    expect(crashLookOf('fighter')).toBe('bomber');
    expect(crashLookOf('loiter')).toBeUndefined();
    expect(crashLookOf('gunship')).toBe('helicopter');
    expect(crashLookOf('transport')).toBe('helicopter');
    expect(crashLookOf('cargo')).toBe('bomber');
  });
});
