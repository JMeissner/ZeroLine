import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import { labelCells } from './labels';
import { edges, type Segment } from './edges';

function grid(rows: string[]): Grid<string> {
  return { width: rows[0]?.length ?? 0, height: rows.length, cells: rows.join('').split('') };
}

const sorted = (segments: Segment[]) =>
  [...segments].sort((a, b) => a.x0 - b.x0 || a.y0 - b.y0 || a.x1 - b.x1 || a.y1 - b.y1);

describe('edges', () => {
  it('finds the borders of a 2 × 2 grid', () => {
    // A B
    // A A
    expect(sorted(edges(grid(['AB', 'AA'])))).toEqual([
      { x0: 1, y0: 0, x1: 1, y1: 1 },
      { x0: 1, y0: 1, x1: 2, y1: 1 },
    ]);
  });

  it('merges runs along an L-shape into single segments, without duplicates', () => {
    // A A A
    // A B B
    // A B B
    const segments = edges(grid(['AAA', 'ABB', 'ABB']));
    expect(sorted(segments)).toEqual([
      { x0: 1, y0: 1, x1: 1, y1: 3 },
      { x0: 1, y0: 1, x1: 3, y1: 1 },
    ]);
  });

  it('finds nothing in a uniform grid', () => {
    expect(edges(grid(['AA', 'AA']))).toEqual([]);
  });
});

describe('labelCells', () => {
  it('puts the label inside the sector, even for a U-shape whose centroid is outside', () => {
    // A . A
    // A . A
    // A A A   (sector 0 is a U; sector 1 fills the inside)
    const sectors: Grid<number> = { width: 3, height: 3, cells: [0, 1, 0, 0, 1, 0, 0, 0, 0] };
    const [u, inside] = labelCells(sectors, 2);
    expect(u).toBeDefined();
    expect(sectors.cells[u!.y * 3 + u!.x]).toBe(0);
    expect(inside).toEqual({ x: 1, y: 0 });
  });

  it('gives no cell for a sector without cells', () => {
    expect(labelCells({ width: 1, height: 1, cells: [0] }, 2)).toEqual([{ x: 0, y: 0 }, undefined]);
  });
});
