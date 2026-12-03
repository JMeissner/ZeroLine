import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import { type SectorView, Side } from '../bridge/snapshot';
import { CAPTURE_ALPHA, CONTESTED_ALPHA, WASH_ALPHA } from './palette';
import { borders, captureAlpha, contestedPulse, flashStrength, frontLine, markers, sectorKey, sectorRuns, washAlpha } from './territory';

/** `AAB` / `ACB`: three sectors, 3 × 2 cells. */
const GRID: Grid<number> = { width: 3, height: 2, cells: [0, 0, 1, 0, 2, 1] };

const sector = (holder: Side, more: Partial<SectorView> = {}): SectorView => ({
  holder,
  capture: 0,
  contested: false,
  supplied: true,
  forward: false,
  ...more,
});

describe('sectorRuns', () => {
  it('lists each sector as row runs', () => {
    expect(sectorRuns(GRID, 3)).toEqual([
      [
        { x: 0, y: 0, length: 2 },
        { x: 0, y: 1, length: 1 },
      ],
      [
        { x: 2, y: 0, length: 1 },
        { x: 2, y: 1, length: 1 },
      ],
      [{ x: 1, y: 1, length: 1 }],
    ]);
  });
});

describe('borders', () => {
  it('groups border segments by sector pair, merging runs', () => {
    const all = borders(GRID);
    expect(all.map((b) => [b.a, b.b])).toEqual([
      [0, 1],
      [0, 2],
      [1, 2],
    ]);
    // A | B along column 2 for both rows: one segment.
    expect(all[0]?.segments).toEqual([{ x0: 2, y0: 0, x1: 2, y1: 1 }]);
    // A over C (row border at y 1, x 1–2) and A beside C (column 1, row 1).
    expect(all[1]?.segments).toEqual([
      { x0: 1, y0: 1, x1: 2, y1: 1 },
      { x0: 1, y0: 1, x1: 1, y1: 2 },
    ]);
    expect(all[2]?.segments).toEqual([{ x0: 2, y0: 1, x1: 2, y1: 2 }]);
  });

  it('splits a row run where the pair changes', () => {
    // `AB` over `BA`: the row border has two pairs next to each other, both (A, B).
    const grid: Grid<number> = { width: 3, height: 2, cells: [0, 1, 2, 1, 0, 2] };
    const ab = borders(grid).find((b) => b.a === 0 && b.b === 1);
    expect(ab?.segments.filter((s) => s.y0 === s.y1)).toEqual([
      { x0: 0, y0: 1, x1: 1, y1: 1 },
      { x0: 1, y0: 1, x1: 2, y1: 1 },
    ]);
  });
});

describe('frontLine', () => {
  it('is the borders between sectors different sides hold', () => {
    const all = borders(GRID);
    const { front, quiet } = frontLine(all, [Side.Defender, Side.Attacker, Side.Defender]);
    expect(front.map((b) => [b.a, b.b])).toEqual([
      [0, 1],
      [1, 2],
    ]);
    expect(quiet.map((b) => [b.a, b.b])).toEqual([[0, 2]]);
  });
});

describe('markers', () => {
  it('flags the viewer side’s sectors, dimmed when cut off, and marks forward sectors', () => {
    expect(markers(sector(Side.Defender), Side.Defender)).toEqual([{ kind: 'flag', side: Side.Defender, dim: false }]);
    expect(markers(sector(Side.Defender, { supplied: false }), Side.Defender)).toEqual([
      { kind: 'flag', side: Side.Defender, dim: true },
    ]);
    expect(markers(sector(Side.Attacker, { forward: true }), Side.Defender)).toEqual([{ kind: 'chevron' }]);
    expect(markers(sector(Side.Attacker, { forward: true }), Side.Attacker)).toEqual([
      { kind: 'flag', side: Side.Attacker, dim: false },
      { kind: 'chevron' },
    ]);
    // The debug view reads as the player (the defender).
    expect(markers(sector(Side.Attacker), 'all')).toEqual([]);
  });
});

describe('sectorKey, pulses and flashes', () => {
  it('changes with anything that changes the picture', () => {
    const base = sector(Side.Defender);
    const keys = [
      base,
      { ...base, holder: Side.Attacker },
      { ...base, capture: 0.5 },
      { ...base, contested: true },
      { ...base, supplied: false },
      { ...base, forward: true },
    ].map(sectorKey);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it('pulses a contested wash and fades a flash out', () => {
    expect(contestedPulse(0)).toBeCloseTo(0.7);
    expect(contestedPulse(500)).toBeCloseTo(1);
    expect(flashStrength(0, 1500)).toBe(1);
    expect(flashStrength(750, 1500)).toBeCloseTo(0.5);
    expect(flashStrength(1500, 1500)).toBe(0);
    expect(flashStrength(-1, 1500)).toBe(0);
  });
});

describe('washAlpha and captureAlpha', () => {
  it('washes no own ground, in each view', () => {
    expect(washAlpha(sector(Side.Defender), Side.Defender, 0)).toBe(0);
    expect(washAlpha(sector(Side.Attacker), Side.Attacker, 0)).toBe(0);
    // The debug view reads as the player (the defender).
    expect(washAlpha(sector(Side.Defender), 'all', 0)).toBe(0);
    expect(washAlpha(sector(Side.Defender, { contested: true }), Side.Defender, 500)).toBe(0);
  });

  it('keeps the wash on enemy ground, pulsing while contested', () => {
    expect(washAlpha(sector(Side.Attacker), Side.Defender, 0)).toBe(WASH_ALPHA);
    expect(washAlpha(sector(Side.Defender), Side.Attacker, 0)).toBe(WASH_ALPHA);
    expect(washAlpha(sector(Side.Attacker), 'all', 0)).toBe(WASH_ALPHA);
    expect(washAlpha(sector(Side.Attacker, { contested: true }), Side.Defender, 0)).toBeCloseTo(WASH_ALPHA * 0.7);
  });

  it('pulses an own contested sector on the capture layer, from a floor', () => {
    const own = sector(Side.Defender, { contested: true });
    expect(captureAlpha(own, Side.Defender, 500)).toBeCloseTo(CONTESTED_ALPHA);
    expect(captureAlpha(own, Side.Defender, 0)).toBeCloseTo(CONTESTED_ALPHA * 0.7);
    expect(captureAlpha({ ...own, capture: 0.8 }, Side.Defender, 500)).toBeCloseTo(0.8 * CAPTURE_ALPHA);
    // Uncontested, or on enemy ground: the progress alone, no pulse.
    expect(captureAlpha(sector(Side.Defender, { capture: 0.5 }), Side.Defender, 0)).toBeCloseTo(0.5 * CAPTURE_ALPHA);
    expect(captureAlpha(sector(Side.Attacker, { contested: true, capture: 0.5 }), Side.Defender, 0)).toBeCloseTo(0.5 * CAPTURE_ALPHA);
    expect(captureAlpha(sector(Side.Attacker, { contested: true }), Side.Defender, 0)).toBe(0);
  });
});
