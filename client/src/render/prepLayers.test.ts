import { describe, expect, it } from 'vitest';
import { DEPLOY_DIM_ALPHA } from './palette';
import { dimPixels } from './DeploymentLayer';
import { lookOf, mineDots } from './StructureLayer';
import { zoneLabel } from './ZoneLayer';

describe('the prep layers', () => {
  it('labels a zone with how many squads hold it', () => {
    expect(zoneLabel(0)).toBe('0 squads');
    expect(zoneLabel(1)).toBe('1 squad');
    expect(zoneLabel(3)).toBe('3 squads');
  });

  it('dims every cell outside the deployment sectors', () => {
    // Sectors 0 1 / 1 2; the player deploys in sector 1.
    const sectors = { width: 2, height: 2, cells: [0, 1, 1, 2] };
    const out = new Uint8Array(16);
    dimPixels(sectors, [1], out);
    const alpha = [out[3], out[7], out[11], out[15]];
    const dim = Math.round(DEPLOY_DIM_ALPHA * 255);
    expect(alpha).toEqual([dim, 0, 0, dim]);
  });

  it('draws structures by their catalog id', () => {
    expect(lookOf('sandbags')).toBe('sandbags');
    expect(lookOf('roadblock')).toBe('roadblock');
    expect(lookOf('minefield')).toBe('mines');
    expect(lookOf('dragons_teeth')).toBe('teeth');
    expect(lookOf('barbed_wire')).toBe('wire');
    expect(lookOf(undefined)).toBe('sandbags');
  });

  it("scatters a minefield's dots over its area, every other cell, rows offset", () => {
    const dots = mineDots({ x: 10, y: 20, width: 4, height: 4 });
    expect(dots).toEqual([
      { x: 10.5, y: 20.5 },
      { x: 12.5, y: 20.5 },
      { x: 11.5, y: 22.5 },
      { x: 13.5, y: 22.5 },
    ]);
  });

  it('gives an AT field the same dots, turned, either way round', () => {
    const across = mineDots({ x: 0, y: 0, width: 6, height: 4 }, 3);
    const turned = mineDots({ x: 0, y: 0, width: 4, height: 6 }, 3);
    expect(turned).toHaveLength(across.length);
    expect(turned).toEqual(expect.arrayContaining(across.map(({ x, y }) => ({ x: y, y: x }))));
  });

  it('shows only the dots on cells laid so far, row by row', () => {
    // A 4 × 6 field turned upright, its first two rows (8 cells) laid.
    expect(mineDots({ x: 0, y: 0, width: 4, height: 6 }, 3, 8)).toEqual([
      { x: 0.5, y: 0.5 },
      { x: 3.5, y: 1.5 },
    ]);
  });
});
