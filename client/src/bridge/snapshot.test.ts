import { describe, expect, it } from 'vitest';
import type { SnapshotLayout } from './protocol';
import { decodeSnapshot, Side, sideOf } from './snapshot';
import { packSnapshot, TEST_LAYOUT } from './testSnapshots';

describe('decodeSnapshot', () => {
  it('reads the header and every agent field', () => {
    const buffer = packSnapshot(7, [
      { prev: [1, 2], pos: [1.5, 2.5], side: Side.Defender },
      { prev: [-1, 0.25], pos: [-1, 0.25], side: Side.Attacker },
    ]);

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.tick).toBe(7);
    expect(s.agentCount).toBe(2);
    const { stride, prevX, prevY, x, y, style } = s.fields;
    expect([s.floats[prevX], s.floats[prevY], s.floats[x], s.floats[y]]).toEqual([1, 2, 1.5, 2.5]);
    expect(s.floats[stride + prevY]).toBe(0.25);
    expect(sideOf(s.words[stride + style] ?? -1)).toBe(Side.Attacker);
  });

  it('shares the buffer instead of copying it', () => {
    const buffer = packSnapshot(0, [{ prev: [0, 0], pos: [3, 4], side: Side.Defender }]);
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.floats.buffer).toBe(buffer);
    expect(s.words.buffer).toBe(buffer);
  });

  it('rejects a snapshot from a different layout version', () => {
    const layout: SnapshotLayout = { ...TEST_LAYOUT, version: 2 };
    expect(() => decodeSnapshot(packSnapshot(0, []), layout)).toThrow(/version 1.*version 2/);
  });

  it('rejects a truncated snapshot', () => {
    const buffer = packSnapshot(0, [{ prev: [0, 0], pos: [0, 0], side: Side.Defender }]).slice(0, 20);
    expect(() => decodeSnapshot(buffer, TEST_LAYOUT)).toThrow(/expected 32/);
  });
});
