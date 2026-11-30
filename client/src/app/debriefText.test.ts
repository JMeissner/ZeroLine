import { describe, expect, it } from 'vitest';
import type { Catalog, MapDef, MissionResult } from '../bridge/protocol';
import { briefingView, missionCard, objectivePanelText, objectiveText } from './briefingText';
import { debriefView } from './debriefText';

const MAP = {
  name: 'River town',
  sectors: [
    { key: 'A', name: 'Old town' },
    { key: 'B', name: 'Church hill' },
    { key: 'C', name: 'West road' },
  ],
  destructibles: [
    { kind: 'bridge', name: 'North bridge', area: { x: 0, y: 0, width: 1, height: 1 }, hp: 1 },
    { kind: 'bridge', name: 'Town bridge', area: { x: 0, y: 0, width: 1, height: 1 }, hp: 1 },
  ],
} as unknown as MapDef;

const COUNTS = {
  start: { defender: 100, attacker: 0 },
  arrived: 300,
  lost: 1,
  retaken: 0,
  spent: { defender: 0, attacker: 3 },
  strikes: { defender: 0, attacker: 1 },
  blown: 0,
};

/** The assault started at tick 600 (prep took 30 s). */
const LOST: MissionResult = {
  outcome: { kind: 'lost', reason: { kind: 'sectorLost', sector: 1 } },
  since: 600,
  at: 600 + 460 * 20,
  held: 460,
  breach: { sector: 0, taken: 600 + 185 * 20, reported: 600 + 130 * 20, broke: 3, destroyed: 1, strikes: 2 },
  counts: COUNTS,
  moments: [
    { tick: 600 + 185 * 20, moment: { kind: 'sectorTaken', sector: 0, by: 'attacker' } },
    { tick: 600 + 460 * 20, moment: { kind: 'sectorTaken', sector: 1, by: 'attacker' } },
  ],
};

describe('the debrief', () => {
  it('says why it was lost, where it started, and what followed', () => {
    const d = debriefView(LOST, MAP);
    expect(d.title).toBe('Lost: Church hill fell at 7:40');
    expect(d.outcome).toBe('lost');
    expect(d.story).toEqual([
      'It started at Old town.',
      'The enemy massed there from 2:10 and took it at 3:05.',
      'Three of your squads broke there; one squad was destroyed; enemy strikes hit it twice.',
      'Then Church hill at 7:40.',
    ]);
    expect(d.card).toBeUndefined();
  });

  it('tells a breach nobody reported, and a battle where nothing fell', () => {
    const quiet: MissionResult = {
      ...LOST,
      breach: { sector: 0, taken: 600 + 65 * 20, broke: 0, destroyed: 0, strikes: 0 },
      moments: [],
    };
    expect(debriefView(quiet, MAP).story).toEqual(['It started at Old town.', 'The enemy took it at 1:05 without a report.']);
    const won: MissionResult = {
      since: LOST.since,
      at: LOST.at,
      counts: LOST.counts,
      outcome: { kind: 'won', reason: 'held' },
      held: 600,
      card: {
        terms: [
          { kind: 'held', count: 3, points: 1200 },
          { kind: 'kept', count: 80, points: 800 },
          { kind: 'secondsLeft', count: 0, points: 0 },
        ],
        total: 2000,
        tier: 'silver',
      },
      moments: [],
    };
    const d = debriefView(won, MAP);
    expect(d.title).toBe('Won: held until 10:00 · Silver');
    expect(d.story).toEqual(['No sector fell.']);
    expect(d.card).toEqual([
      { label: '3 sectors held', points: 1200 },
      { label: '80 soldiers brought through', points: 800 },
      { label: '0:00 to spare', points: 0 },
    ]);
    expect(d.total).toBe(2000);
    const down = debriefView({ ...won, outcome: { kind: 'won', reason: 'bridgesDown' }, held: 271 }, MAP);
    expect(down.title).toBe('Won: the bridges were down at 4:31 · Silver');
  });
});

describe('the briefing', () => {
  const hold = { kind: 'holdTheLine', seconds: 600, keep: [2, 1], bridges: [], score: { per: {}, tiers: {} } } as unknown as NonNullable<
    Catalog['mission']['objective']
  >;
  const blow = { ...hold, kind: 'demolish', keep: [2], bridges: [0, 1] } as typeof hold;

  it('says the objective in one line', () => {
    expect(objectiveText(hold, MAP)).toBe('Hold West road and Church hill for 10:00');
    expect(objectiveText(blow, MAP)).toBe('Blow North bridge and Town bridge by 10:00. Keep West road.');
    expect(objectivePanelText(hold, MAP)).toBe('Hold West road and Church hill');
    expect(objectivePanelText(blow, MAP)).toBe('Blow North bridge and Town bridge');
  });

  it('lists a mission by its setup file, and briefs from the catalog', () => {
    const setup = {
      briefing: { name: 'Hold the line', text: 'Hold.' },
      objective: { kind: 'holdTheLine', keep: ['West road', 'Church hill'], seconds: 600 },
    } as unknown as Parameters<typeof missionCard>[1];
    expect(missionCard('river-town', setup)).toEqual({
      id: 'river-town',
      name: 'Hold the line',
      objective: 'Hold West road and Church hill for 10:00',
    });
    const catalog = {
      abilities: [{ name: 'Artillery barrage' }],
      mission: {
        player: 'defender',
        budget: 2000,
        waves: 4,
        doctrine: 'Steamroller',
        briefing: { name: 'Hold the line', text: 'Hold.' },
        objective: hold,
        abilities: { defender: { use: [0] }, attacker: { use: [] } },
      },
    } as unknown as Catalog;
    expect(briefingView(catalog, MAP)).toEqual({
      name: 'Hold the line',
      text: 'Hold.',
      objective: 'Hold West road and Church hill for 10:00',
      enemy: 'Steamroller · 4 waves',
      budget: 2000,
      abilities: ['Artillery barrage'],
    });
  });
});
