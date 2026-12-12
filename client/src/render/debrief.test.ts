import { describe, expect, it } from 'vitest';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, MissionResult } from '../bridge/protocol';
import { debriefMarks } from './debrief';

/** 4 × 1 cells of 10 m: sector 0 west, sector 1 east. */
const SECTORS: Grid<number> = { width: 4, height: 1, cells: [0, 0, 1, 1] };
const MAP = { cellSize: 10, sectors: [{ key: 'A', name: 'West' }, { key: 'B', name: 'East' }] } as unknown as MapDef;

const RESULT: MissionResult = {
  outcome: { kind: 'lost', reason: { kind: 'sectorLost', sector: 0 } },
  since: 100,
  at: 2500,
  held: 120,
  counts: {
    start: { defender: 0, attacker: 0 },
    arrived: 0,
    lost: 1,
    retaken: 0,
    bought: { defender: 0, attacker: 0 },
    strikes: { defender: 0, attacker: 0 },
    blown: 0,
  },
  moments: [
    { tick: 500, moment: { kind: 'massing', sector: 0, at: { x: 38, y: 5 } } },
    { tick: 700, moment: { kind: 'strike', side: 'attacker', ability: 0, at: { x: 12, y: 5 } } },
    { tick: 700, moment: { kind: 'strike', side: 'defender', ability: 0, at: { x: 30, y: 5 } } },
    { tick: 900, moment: { kind: 'squadBroke', side: 'defender', unit: 0, at: { x: 8, y: 4 } } },
    { tick: 900, moment: { kind: 'squadBroke', side: 'attacker', unit: 0, at: { x: 30, y: 4 } } },
    { tick: 1300, moment: { kind: 'squadDestroyed', side: 'defender', unit: 0, at: { x: 9, y: 6 } } },
    { tick: 2500, moment: { kind: 'sectorTaken', sector: 0, by: 'attacker' } },
    { tick: 2600, moment: { kind: 'sectorTaken', sector: 1, by: 'defender' } },
  ],
};

describe('the debrief marks', () => {
  it("marks the player's losses, the enemy's pushes and strikes, and the sectors lost in order", () => {
    expect(debriefMarks(RESULT, MAP, SECTORS)).toEqual([
      // The push: from where it gathered to the nearest cell of the sector it named.
      { kind: 'push', from: { x: 38, y: 5 }, to: { x: 15, y: 5 }, label: '0:20' },
      { kind: 'strike', at: { x: 12, y: 5 } },
      { kind: 'broke', at: { x: 8, y: 4 }, label: '0:40' },
      { kind: 'destroyed', at: { x: 9, y: 6 }, label: '1:00' },
      { kind: 'lost', at: { x: 5, y: 5 }, label: '1 · 2:00' },
    ]);
  });
});
