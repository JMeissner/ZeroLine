import { describe, expect, it } from 'vitest';
import type { MapDef } from '../bridge/protocol';
import { testMap } from '../bridge/testMaps';
import { intelText } from './intelText';

const MAP: MapDef = {
  ...testMap(['..', '..']),
  sectors: [
    { key: 'A', name: 'East suburb' },
    { key: 'B', name: 'Old town' },
  ],
};

describe('intelText', () => {
  it('says what the commander plans in one plain line', () => {
    const at = { x: 1, y: 2 };
    expect(intelText({ kind: 'probing', sector: 1 }, MAP)).toBe('Enemy probing Old town');
    expect(intelText({ kind: 'massing', sector: 1, at, armor: false }, MAP)).toBe('Enemy massing opposite Old town');
    expect(intelText({ kind: 'massing', sector: 1, at, armor: true }, MAP)).toBe('Enemy armor massing opposite Old town');
    expect(intelText({ kind: 'attacking', sector: 1 }, MAP)).toBe('Enemy attacking Old town');
    expect(intelText({ kind: 'reserveCommitted', sector: 1 }, MAP)).toBe('Enemy reserves moving up to Old town');
    expect(intelText({ kind: 'attacking', sector: 7 }, MAP)).toBe('Enemy attacking Sector 7');
    expect(intelText({ kind: 'fixing', sector: 1 }, MAP, 1)).toBe('Enemy fire pinning Old town');
    expect(intelText({ kind: 'bypassing', sector: 1 }, MAP, 0)).toBe('Enemy armor bypassing toward Old town');
    expect(intelText({ kind: 'sieging', sector: 0 }, MAP, 0)).toBe('Enemy shelling East suburb ahead of an attack');
    expect(intelText({ kind: 'infiltrating', through: 0 }, MAP, 0)).toBe('Enemy patrol slipping through East suburb');
    const entry = MAP.entries[0]?.name ?? 'entry 0';
    expect(intelText({ kind: 'column', entry: 0 }, MAP, 0)).toBe(`Enemy column coming in on ${entry}`);
  });

  it('gives what it feels as an intercepted shout, a few ways each', () => {
    const regroup = (pick: number) => intelText({ kind: 'regrouping', sector: 1 }, MAP, pick);
    expect(regroup(2)).toBe('"Attack on Old town failed! We need to try something new!"');
    expect(new Set([0, 1, 2].map(regroup)).size).toBe(3);
    expect(intelText({ kind: 'avoiding', sector: 0 }, MAP, 0)).toBe('"East suburb costs too much. Find another way in!"');
    expect(intelText({ kind: 'shifting', from: 0, to: 1 }, MAP, 1)).toBe('"They\'re reinforcing East suburb! Shift to Old town!"');
    expect(intelText({ kind: 'exploiting', sector: 1 }, MAP, 1)).toBe('"They\'re breaking! Push on to Old town, don\'t stop!"');
    // A change of plan says why, never the doctrine.
    const change = intelText({ kind: 'changing', doctrine: 3, tactic: 'feint', why: 'setbacks' }, MAP, 0);
    expect(change).toBe('"That failed. We need to try something new!"');
    expect(change).not.toMatch(/feint/i);
  });
});
