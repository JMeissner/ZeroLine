import { describe, expect, it } from 'vitest';
import { dashes } from './dashes';

describe('dashes', () => {
  it('cut a line into dashes and gaps, starting with a dash', () => {
    expect(
      dashes(
        [
          [0, 0],
          [7, 0],
        ],
        false,
        [2, 1],
      ),
    ).toEqual([
      [
        [0, 0],
        [2, 0],
      ],
      [
        [3, 0],
        [5, 0],
      ],
      [
        [6, 0],
        [7, 0],
      ],
    ]);
  });

  it('run on around a corner, bending the dash that crosses it', () => {
    expect(
      dashes(
        [
          [0, 0],
          [1, 0],
          [1, 3],
        ],
        false,
        [2, 2],
      ),
    ).toEqual([
      [
        [0, 0],
        [1, 0],
        [1, 1],
      ],
    ]);
  });

  it('go back to the first point on a closed line', () => {
    const square: [number, number][] = [
      [0, 0],
      [2, 0],
      [2, 2],
      [0, 2],
    ];
    const pieces = dashes(square, true, [1, 1]);
    expect(pieces).toHaveLength(4);
    expect(pieces[3]).toEqual([
      [0, 2],
      [0, 1],
    ]);
  });

  it('repeat an odd pattern twice over, as SVG does', () => {
    const line: [number, number][] = [
      [0, 0],
      [4, 0],
    ];
    expect(dashes(line, false, [1])).toEqual(dashes(line, false, [1, 1]));
  });

  it('give the whole line for a pattern that draws nothing', () => {
    const line: [number, number][] = [
      [0, 0],
      [4, 0],
    ];
    expect(dashes(line, false, [])).toEqual([line]);
    expect(dashes(line, false, [0, 0])).toEqual([line]);
    expect(dashes(line, false, [2, -1])).toEqual([line]);
  });
});
