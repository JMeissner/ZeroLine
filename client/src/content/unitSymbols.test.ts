import { describe, expect, it } from 'vitest';
import units from '../../../content/units.json';
import type { CatalogClass, CatalogUnit } from '../bridge/protocol';
import { markOf, movementOf, UNIT_MARKS } from './unitSymbols';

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
