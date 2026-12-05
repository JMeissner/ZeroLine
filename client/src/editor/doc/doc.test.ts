import { describe, expect, it } from 'vitest';
import type { Doc } from './doc';
import { toDoc } from './doc';
import { duplicateFeatures, insertVertex, moveFeatures, nextId, removeFeatures, removeVertex, reorder, snapVertex, toggleCorner, uniqueName } from './edits';
import { MAX_STEPS, record, redo, startHistory, undo } from './history';
import { FILE_NAME, newMap, sizeProblem, titleOf } from './newMap';

const MAP = newMap('Test', 200, 100, 100);

describe('newMap', () => {
  it('makes one sector over the map, an entry on its east edge and a rally point in its middle', () => {
    expect(MAP.sectors).toEqual([{ id: 's1', name: 'Whole map', points: [[0, 0], [200, 0], [200, 100], [0, 100]] }]);
    expect(MAP.points).toEqual([
      { id: 'p1', kind: 'entry', name: 'East edge', at: [199, 51] },
      { id: 'p2', kind: 'rally', name: 'Centre', at: [101, 51] },
    ]);
  });

  it('checks sizes and file names', () => {
    expect(sizeProblem(640)).toBeUndefined();
    expect(sizeProblem(641)).toBe('a multiple of 2 m');
    expect(sizeProblem(4096)).toBe('at most 3072 m');
    expect(sizeProblem(0)).toBe('at least 2 m');
    expect(FILE_NAME.test('river-town')).toBe(true);
    expect(FILE_NAME.test('River town')).toBe(false);
    expect(titleOf('my-new-map')).toBe('My new map');
  });
});

describe('edits', () => {
  const road = { id: 'r1', class: 'minor', points: [[0, 0], [10, 0], [20, 0]] as [number, number][], smooth: true, corners: [1, 2] };
  const doc: Doc = { ...MAP, roads: [road] };
  const key = { list: 'roads' as const, id: 'r1' };

  it('fills in missing lists', () => {
    expect(toDoc({ format: 1, name: 'x', cellSize: 2, size: { width: 4, height: 4 } }).areas).toEqual([]);
  });

  it('snaps vertices to half meters', () => {
    expect(snapVertex([1.26, -0.2])).toEqual([1.5, 0]);
  });

  it('inserts and removes points, keeping the corners on theirs', () => {
    const inserted = insertVertex(doc, key, 1, [5, 1]);
    expect(inserted.roads[0]).toEqual({ ...road, points: [[0, 0], [5, 1], [10, 0], [20, 0]], corners: [2, 3] });
    const removed = removeVertex(inserted, key, 2);
    expect(removed.roads[0]).toEqual({ ...road, points: [[0, 0], [5, 1], [20, 0]], corners: [2] });
    const short = removeVertex(removeVertex(doc, key, 0), key, 0);
    expect(short.roads[0]?.points).toHaveLength(2);
  });

  it('toggles corners and drops an empty list of them', () => {
    const once = toggleCorner(doc, key, 1);
    expect(once.roads[0]?.corners).toEqual([2]);
    expect(toggleCorner(once, key, 2).roads[0]).not.toHaveProperty('corners');
  });

  it('moves, duplicates, reorders and removes', () => {
    expect(moveFeatures(doc, [key], [1, 2]).roads[0]?.points[0]).toEqual([1, 2]);
    const copy = duplicateFeatures(doc, [{ list: 'points', id: 'p1' }], [0, -10]);
    expect(copy.doc.points.at(-1)).toEqual({ id: 'p3', kind: 'entry', name: 'East edge 1', at: [199, 41] });
    const two = { ...doc, areas: [{ id: 'a1', kind: 'forest', points: [] }, { id: 'a2', kind: 'field', points: [] }] };
    expect(reorder(two, { list: 'areas', id: 'a1' }, 1).areas.map((a) => a.id)).toEqual(['a2', 'a1']);
    expect(removeFeatures(doc, [key]).roads).toEqual([]);
  });

  it('finds free ids and names', () => {
    expect(nextId(doc, 'roads')).toBe('r2');
    expect(nextId({ ...doc, areas: [{ id: 'r2', kind: 'forest', points: [] }] }, 'roads')).toBe('r3');
    expect(uniqueName(doc, 'points', 'Entry')).toBe('Entry 1');
  });
});

describe('history', () => {
  const a = MAP;
  const b = { ...MAP, name: 'B' };
  const c = { ...MAP, name: 'C' };

  it('undoes and redoes, and a new edit drops what was undone', () => {
    let h = record(record(startHistory(a), b), c);
    h = undo(h);
    expect(h.present).toBe(b);
    h = redo(h);
    expect(h.present).toBe(c);
    h = record(undo(h), a);
    expect(h.future).toEqual([]);
    expect(undo(undo(h)).present).toBe(a);
  });

  it('folds edits of one group into one step', () => {
    let h = record(startHistory(a), b, 'drag-1');
    h = record(h, c, 'drag-1');
    expect(h.past).toEqual([a]);
    expect(undo(h).present).toBe(a);
    expect(record(h, b, 'drag-2').past).toHaveLength(2);
  });

  it(`keeps at most ${MAX_STEPS} steps`, () => {
    let h = startHistory(a);
    for (let i = 0; i < MAX_STEPS + 10; i++) h = record(h, { ...a, name: String(i) });
    expect(h.past).toHaveLength(MAX_STEPS);
  });
});
