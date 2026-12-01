import { describe, expect, it } from 'vitest';
import type { TimelineMark } from '../../state/store';
import { labelLeft, layoutTimeline } from './timelineLayout';

const mark = (at: number, label: string): TimelineMark => ({ at, time: `${at}`, label, kind: 'wave' });

describe('the timeline layout', () => {
  it('keeps labels in one row when there is room', () => {
    const placed = layoutTimeline([mark(0, 'Assault'), mark(300, 'Wave 2'), mark(600, 'Held')], 600, 1000);
    expect(placed.map((p) => p.row)).toEqual([0, 0, 0]);
    expect(placed.map((p) => p.x)).toEqual([0, 500, 1000]);
  });

  it('moves a label that would collide to another row, and no two labels in a row overlap', () => {
    const marks = [mark(100, 'Massing · Old town'), mark(105, '1 Old town'), mark(110, 'Wave 3'), mark(400, 'Lost'), mark(0, 'Assault')];
    const width = 800;
    const placed = layoutTimeline(marks, 400, width);
    expect(new Set(placed.map((p) => p.row)).size).toBeGreaterThan(1);
    for (const a of placed) {
      for (const b of placed) {
        if (a === b || a.row !== b.row) continue;
        const [l, r] = labelLeft(a, width) < labelLeft(b, width) ? [a, b] : [b, a];
        expect(labelLeft(l, width) + l.width).toBeLessThanOrEqual(labelLeft(r, width) + 1e-9);
      }
    }
  });
});
