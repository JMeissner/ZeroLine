import { describe, expect, it } from 'vitest';
import { decodeRows, decodeSectors, decodeTerrain } from './mapGrid';
import { testMap } from './testMaps';

describe('decodeRows', () => {
  it('decodes a 3 × 2 map row by row', () => {
    const map = testMap(['.~^', '==T']);
    expect(decodeTerrain(map)).toEqual({
      width: 3,
      height: 2,
      cells: ['open', 'water', 'hill', 'road', 'road', 'forest'],
    });
  });

  it('decodes sectors as indexes into the sector list', () => {
    const map = testMap(['...', '...'], ['ABB', 'AAB']);
    expect(decodeSectors(map).cells).toEqual([0, 1, 1, 0, 0, 1]);
  });

  it('throws on an unknown symbol', () => {
    expect(() => decodeTerrain(testMap(['.x.', '...']))).toThrow('map tile (1, 0): unknown symbol "x"');
  });

  it('throws on a short row or a missing row', () => {
    const lookup = new Map([['.', 0]]);
    expect(() => decodeRows(['..', '.'], 2, 2, lookup)).toThrow('map row 1 has 1 cells, expected 2');
    expect(() => decodeRows(['..'], 2, 2, lookup)).toThrow('map has 1 rows, expected 2');
  });
});
