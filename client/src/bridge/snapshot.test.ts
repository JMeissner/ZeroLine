import { describe, expect, it } from 'vitest';
import type { SnapshotLayout } from './protocol';
import { decodeSnapshot, Side, sideOf, squadSlotOf } from './snapshot';
import { packSnapshot, TEST_LAYOUT } from './testSnapshots';

describe('decodeSnapshot', () => {
  it('reads the header and every agent field', () => {
    const buffer = packSnapshot(7, {
      agents: [
        { prev: [1, 2], pos: [1.5, 2.5], side: Side.Defender, squadSlot: 1 },
        { prev: [-1, 0.25], pos: [-1, 0.25], side: Side.Attacker, squadSlot: 300 },
      ],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.tick).toBe(7);
    expect(s.agentCount).toBe(2);
    const { stride, prevX, prevY, x, y, style } = s.fields;
    expect([s.floats[prevX], s.floats[prevY], s.floats[x], s.floats[y]]).toEqual([1, 2, 1.5, 2.5]);
    expect(s.floats[stride + prevY]).toBe(0.25);
    expect(sideOf(s.words[stride + style] ?? -1)).toBe(Side.Attacker);
    expect(squadSlotOf(s.words[stride + style] ?? 0)).toBe(300);
  });

  it('reads squads and destructibles after the agents', () => {
    const buffer = packSnapshot(3, {
      agents: [{ prev: [0, 0], pos: [0, 0], side: Side.Attacker, squadSlot: 1 }],
      squads: [
        { ref: { index: 1, version: 1 }, side: Side.Attacker, unit: 5, status: 'noRoute', centroid: [10, 20], target: [30, 40] },
        { ref: { index: 2, version: 3 }, side: Side.Defender, unit: 0, status: 'holding', centroid: [1, 2] },
      ],
      destroyed: [false, true],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.squads).toEqual([
      { ref: { index: 1, version: 1 }, side: Side.Attacker, unit: 5, status: 'noRoute', centroid: { x: 10, y: 20 }, target: { x: 30, y: 40 } },
      { ref: { index: 2, version: 3 }, side: Side.Defender, unit: 0, status: 'holding', centroid: { x: 1, y: 2 }, target: { x: 1, y: 2 } },
    ]);
    expect(s.destroyed).toEqual([false, true]);
  });

  it('shares the buffer instead of copying it', () => {
    const buffer = packSnapshot(0, { agents: [{ prev: [0, 0], pos: [3, 4], side: Side.Defender }] });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.floats.buffer).toBe(buffer);
    expect(s.words.buffer).toBe(buffer);
  });

  it('rejects a snapshot from a different layout version', () => {
    const layout: SnapshotLayout = { ...TEST_LAYOUT, version: 3 };
    expect(() => decodeSnapshot(packSnapshot(0, {}), layout)).toThrow(/version 2.*version 3/);
  });

  it('rejects a truncated snapshot', () => {
    const buffer = packSnapshot(0, { agents: [{ prev: [0, 0], pos: [0, 0], side: Side.Defender }], destroyed: [false] }).slice(0, 40);
    expect(() => decodeSnapshot(buffer, TEST_LAYOUT)).toThrow(/expected 44/);
  });
});
