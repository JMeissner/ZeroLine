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
  it('says one short line per report', () => {
    const at = { x: 1, y: 2 };
    expect(intelText({ kind: 'probing', sector: 1 }, MAP)).toBe('Enemy probing Old town');
    expect(intelText({ kind: 'massing', sector: 1, at, armor: false }, MAP)).toBe('Enemy massing opposite Old town');
    expect(intelText({ kind: 'massing', sector: 1, at, armor: true }, MAP)).toBe('Enemy armor massing opposite Old town');
    expect(intelText({ kind: 'attacking', sector: 1 }, MAP)).toBe('Enemy attacking Old town');
    expect(intelText({ kind: 'reserveCommitted', sector: 1 }, MAP)).toBe('Enemy reserves moving up to Old town');
    expect(intelText({ kind: 'regrouping' }, MAP)).toBe('Enemy regrouping');
    expect(intelText({ kind: 'attacking', sector: 7 }, MAP)).toBe('Enemy attacking Sector 7');
  });
});
