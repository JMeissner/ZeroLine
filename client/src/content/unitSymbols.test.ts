import { describe, expect, it } from 'vitest';
import units from '../../../content/units.json';
import type { CatalogClass, CatalogUnit } from '../bridge/protocol';
import { ECHELON_MARKS, ECHELON_TOP, markOf, movementOf, UNIT_MARKS } from './unitSymbols';

describe('unit symbols', () => {
  it('gives every unit in content its own mark, so a new unit gets one on purpose', () => {
    const ids = (units as { id: string }[]).map((u) => u.id);
    expect(ids.filter((id) => UNIT_MARKS[id] === undefined)).toEqual([]);
    // Each unit type reads differently.
    expect(new Set(ids.map((id) => markOf(id, 'foot'))).size).toBe(ids.length);
  });

  it('falls back to the cross on foot and the oval for a vehicle', () => {
    const cross = UNIT_MARKS.rifle_squad;
    expect(markOf('new_squad', 'foot')).toBe(cross);
    expect(markOf(undefined, 'foot')).toBe(cross);
    const oval = markOf('new_tank', 'vehicle');
    expect(oval).not.toBe(cross);
    // The APC is mechanized infantry: the cross inside the oval.
    expect(UNIT_MARKS.apc?.endsWith(oval)).toBe(true);
  });

  it('puts the echelon marks above the frame, centered, each one different', () => {
    for (const path of Object.values(ECHELON_MARKS)) {
      // The points: M x y, the arcs' end points, H x and V y.
      const xs = [...path.matchAll(/(?:M|0 1 1 |H)(-?[\d.]+)/g)].map((m) => Number(m[1]));
      const ys = [...path.matchAll(/(?:M-?[\d.]+ |0 1 1 -?[\d.]+ |V)(-?[\d.]+)/g)].map((m) => Number(m[1]));
      expect(xs.length).toBeGreaterThan(0);
      expect(Math.min(...ys)).toBeGreaterThanOrEqual(-ECHELON_TOP);
      expect(Math.max(...ys)).toBeLessThan(0);
      expect((Math.min(...xs) + Math.max(...xs)) / 2).toBeCloseTo(12, 0);
    }
    expect(new Set(Object.values(ECHELON_MARKS)).size).toBe(Object.keys(ECHELON_MARKS).length);
  });

  it('reads how a unit moves from its movement class', () => {
    const classes: CatalogClass[] = [
      { id: 'foot', name: 'Foot' },
      { id: 'vehicle', name: 'Vehicle' },
    ];
    const unit = (movement: number) => ({ movement }) as CatalogUnit;
    expect(movementOf(unit(0), classes)).toBe('foot');
    expect(movementOf(unit(1), classes)).toBe('vehicle');
    expect(movementOf(undefined, classes)).toBe('foot');
  });
});
