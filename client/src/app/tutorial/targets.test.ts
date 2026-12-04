import { describe, expect, it } from 'vitest';
import { decodeSectors } from '../../bridge/mapGrid';
import { quiet, tutorialMap } from './fixture';
import { cameraFor, POINT_M, screenRect, sectorBoxes, type TargetGround, worldRect } from './targets';

const map = tutorialMap();
const ground: TargetGround = { map, boxes: sectorBoxes(decodeSectors(map), map.sectors.length) };
/** The whole map (40 × 8 m) on 400 × 80 px: 10 px per m. */
const WHOLE = { x: 0, y: 0, width: 40, height: 8 };
const VIEWPORT = { x: 0, y: 0, width: 400, height: 80 };

describe('tutorial targets', () => {
  it('boxes each sector', () => {
    expect(ground.boxes).toEqual([
      { x: 0, y: 0, width: 10, height: 4 },
      { x: 10, y: 0, width: 10, height: 4 },
    ]);
  });

  it('puts a sector, a bridge and a squad on the screen at two zooms', () => {
    expect(screenRect({ kind: 'sectors', sectors: [1] }, undefined, ground, WHOLE, VIEWPORT)).toEqual({ x: 200, y: 0, width: 200, height: 80 });
    // Zoomed in twice on the middle: 20 px per m.
    const near = { x: 10, y: 2, width: 20, height: 4 };
    expect(screenRect({ kind: 'destructible', destructible: 0 }, undefined, ground, near, VIEWPORT)).toEqual({ x: 160, y: 0, width: 80, height: 80 });
    const facts = { ...quiet(0), squads: [{ ref: { index: 0, version: 1 }, unit: 2, status: 'holding' as const, centroid: { x: 20, y: 4 } }] };
    expect(screenRect({ kind: 'squad', unit: 2, status: undefined }, facts, ground, near, VIEWPORT)).toEqual({ x: 0, y: 0, width: 400, height: 80 });
    expect(screenRect({ kind: 'squad', unit: 0, status: undefined }, facts, ground, near, VIEWPORT)).toBeUndefined();
  });

  it('keeps a point at the map’s edge on the map, and drops what’s off the screen', () => {
    expect(worldRect({ kind: 'point', at: { x: 1, y: 1 } }, undefined, ground)).toEqual({ x: 0, y: 0, width: 1 + POINT_M, height: 8 });
    const right = { x: 30, y: 0, width: 10, height: 8 };
    expect(screenRect({ kind: 'sectors', sectors: [0] }, undefined, ground, right, VIEWPORT)).toBeUndefined();
  });

  it('points at the gathering and the lost sector only when there is one', () => {
    expect(worldRect({ kind: 'massing' }, quiet(0), ground)).toBeUndefined();
    const massing = { ...quiet(0), intel: { kind: 'massing' as const, sector: 0, at: { x: 30, y: 4 }, armor: false } };
    expect(cameraFor([{ kind: 'ui', anchor: 'radio' }, { kind: 'massing' }], massing, ground)).toEqual({ x: 20, y: 4 });
    expect(worldRect({ kind: 'lost' }, { ...quiet(0), lost: [0], lastLost: 0 }, ground)).toEqual({ x: 0, y: 0, width: 20, height: 8 });
    expect(cameraFor([{ kind: 'ui', anchor: 'radio' }], massing, ground)).toBeUndefined();
  });
});
