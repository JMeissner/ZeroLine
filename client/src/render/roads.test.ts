import { describe, expect, it } from 'vitest';
import { testMap } from '../bridge/testMaps';
import { roadCover, roadPath } from './roads';

describe('roads', () => {
  // 2 m cells, a diagonal from the top-left corner, as the importer's own test.
  const diagonal = (width: number) => ({
    ...testMap(['....', '....', '....', '....']),
    roads: [{ name: 'Lane', width, points: [{ x: 0, y: 0 }, { x: 8, y: 8 }] }],
  });
  const rows = (cells: boolean[]) =>
    [0, 1, 2, 3].map((y) => cells.slice(y * 4, y * 4 + 4).map((c) => (c ? '=' : '.')).join(''));

  it('covers the cells whose centers lie within half its width of the line, as the importer paints them', () => {
    expect(rows(roadCover(diagonal(2)))).toEqual(['=...', '.=..', '..=.', '...=']);
    expect(rows(roadCover(diagonal(3)))).toEqual(['==..', '===.', '.===', '..==']);
  });

  it('covers nothing on a map without roads', () => {
    expect(roadCover(testMap(['=='])).some(Boolean)).toBe(false);
  });

  it('is a path in cells', () => {
    expect(roadPath({ name: 'Lane', width: 4, points: [{ x: 0, y: 2 }, { x: 8, y: 6 }] }, 2)).toBe('M0 1L4 3');
  });
});
