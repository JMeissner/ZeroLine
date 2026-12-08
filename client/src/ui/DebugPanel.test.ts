import { describe, expect, it } from 'vitest';
import { SQUAD_STATUSES } from '../bridge/snapshot';
import { NO_SQUADS, type SquadSelection } from '../state/store';
import { countsText, selectionText } from './DebugPanel';

const RIFLES: SquadSelection = {
  kind: 'squad',
  unit: 'Rifle squad',
  unitId: 'rifle_squad',
  name: 'Rifle squad 1',
  sector: 'Old town',
  next: 'advance',
  moves: true,
  side: 'defender',
  status: 'inContact',
  alive: 7,
  size: 10,
  own: true,
  morale: 0.62,
  suppression: 0.4,
  builds: [],
};

describe('the selection line', () => {
  it('names the unit, side, status, strength, morale and suppression', () => {
    expect(selectionText(RIFLES)).toBe('Rifle squad · defender · in contact · 7/10 · morale 0.62 · suppression 0.40');
  });

  it("leaves out an enemy squad's morale", () => {
    expect(selectionText({ ...RIFLES, side: 'attacker', status: 'unknown', own: false, morale: 0 })).toBe(
      'Rifle squad · attacker · unknown · 7/10 · suppression 0.40',
    );
  });

  it('has words for every status', () => {
    const words = [...SQUAD_STATUSES, 'unknown' as const].map((status) => selectionText({ ...RIFLES, status }).split(' · ')[2]);
    expect(words).toEqual([
      'holding',
      'moving',
      'arrived',
      'no route',
      'in contact',
      'assaulting',
      'falling back',
      'routed',
      'garrisoned',
      'pinned',
      'building',
      'unknown',
    ]);
  });
});

describe('the squad counts', () => {
  it('counts squads by status', () => {
    const text = countsText({ ...NO_SQUADS, total: 9, inContact: 3, routed: 2, garrisoned: 1 });
    expect(text).toBe(
      'squads: 9 · moving 0 · arrived 0 · in contact 3 · pinned 0 · falling back 0 · routed 2 · garrisoned 1 · no route 0',
    );
  });
});
