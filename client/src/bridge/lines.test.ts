import { describe, expect, it } from 'vitest';
import { lineCells, lineLength, linePieces } from './lines';

const c = (x: number, y: number) => ({ x, y });

// The same cases as the sim's `core/line.rs` and `orders/tests/lines.rs`: the client must lay,
// price and draw exactly the cells the sim builds.
describe('lines, as the sim has them', () => {
  it('runs along a row or a column', () => {
    expect(lineCells(c(2, 5), c(5, 5))).toEqual([c(2, 5), c(3, 5), c(4, 5), c(5, 5)]);
    expect(lineCells(c(4, 3), c(4, 1))).toEqual([c(4, 3), c(4, 2), c(4, 1)]);
    expect(lineLength(c(2, 5), c(5, 5))).toBe(4);
  });

  it('leaves no gap at a slant, the same cells from either end', () => {
    for (const [a, b] of [
      [c(0, 0), c(5, 5)],
      [c(0, 0), c(7, 3)],
      [c(10, 2), c(3, 9)],
      [c(0, 9), c(1, 0)],
    ] as const) {
      const cells = lineCells(a, b);
      expect(cells[0]).toEqual(a);
      expect(cells.at(-1)).toEqual(b);
      expect(cells.length).toBe(Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + 1);
      for (let i = 1; i < cells.length; i++) {
        const [p, q] = [cells[i - 1], cells[i]];
        expect(p && q && Math.abs(p.x - q.x) + Math.abs(p.y - q.y)).toBe(1);
      }
      expect(lineCells(b, a).reverse()).toEqual(cells);
    }
  });

  it('is as long as its ends are apart, plus the first cell', () => {
    expect(lineLength(c(0, 0), c(3, 4))).toBe(6);
    expect(lineLength(c(0, 0), c(5, 5))).toBe(8);
  });

  it('stands as pieces of the default length, a short rest joining the one before', () => {
    expect(linePieces(c(10, 10), c(19, 10), 4, 2)).toEqual([
      { first: 0, last: 3, length: 4 },
      { first: 4, last: 7, length: 4 },
      { first: 8, last: 9, length: 2 },
    ]);
    expect(linePieces(c(40, 2), c(40, 10), 4, 2)).toEqual([
      { first: 0, last: 3, length: 4 },
      { first: 4, last: 8, length: 5 },
    ]);
    // 11 long on 15 cells: 4 + 4 + 3 of length, every cell in one piece.
    const slanted = linePieces(c(10, 2), c(16, 10), 4, 2);
    expect(slanted.map((p) => p.length)).toEqual([4, 4, 3]);
    expect(slanted[0]?.first).toBe(0);
    expect(slanted.at(-1)?.last).toBe(14);
  });
});
