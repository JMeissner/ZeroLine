import { describe, expect, it } from 'vitest';
import type { Catalog, MapDef, MissionResult } from '../bridge/protocol';
import { testMap } from '../bridge/testMaps';
import { briefingView, missionCard, objectivePanelText, objectiveText } from './briefingText';
import { breaks, debriefView } from './debriefText';
import { timeline } from './debriefTimeline';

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
  bought: { defender: 0, attacker: 0 },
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
    expect(d.title).toBe('Church hill fell at 7:40');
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
    expect(d.title).toBe('Held until 10:00');
    expect(d.tier).toBe('silver');
    expect(d.heldNote).toBe('held to the end');
    expect(d.story).toEqual(['No sector fell.']);
    expect(d.card).toEqual([
      { label: '3 sectors held', points: 1200 },
      { label: '80 soldiers brought through', points: 800 },
      { label: '0:00 to spare', points: 0 },
    ]);
    expect(d.total).toBe(2000);
    const down = debriefView({ ...won, outcome: { kind: 'won', reason: 'bridgesDown' }, held: 271 }, MAP);
    expect(down.title).toBe('The bridges were down at 4:31');
  });
});

describe('the debrief page', () => {
  // Sectors A (Old town) | B (Church hill) | C (West road), 2 m cells, one row.
  const map = { ...testMap(['......'], ['AABBCC']), name: 'River town', sectors: MAP.sectors } as MapDef;
  const catalog = {
    abilities: [{ name: 'Artillery barrage', look: 'shells' }],
    mission: { player: 'defender', briefing: { name: 'Hold the line' }, objective: { seconds: 600 } },
  } as unknown as Catalog;
  const t = (s: number) => 600 + s * 20;
  const result: MissionResult = {
    ...LOST,
    moments: [
      { tick: t(0), moment: { kind: 'wave', wave: 0 } },
      { tick: t(90), moment: { kind: 'wave', wave: 1 } },
      { tick: t(100), moment: { kind: 'squadBroke', side: 'defender', unit: 0, at: { x: 1, y: 1 } } },
      { tick: t(110), moment: { kind: 'squadBroke', side: 'defender', unit: 0, at: { x: 2, y: 1 } } },
      { tick: t(120), moment: { kind: 'squadDestroyed', side: 'defender', unit: 0, at: { x: 3, y: 1 } } },
      { tick: t(125), moment: { kind: 'squadBroke', side: 'defender', unit: 0, at: { x: 5, y: 1 } } },
      { tick: t(130), moment: { kind: 'massing', sector: 0, at: { x: 20, y: 1 } } },
      { tick: t(140), moment: { kind: 'strike', side: 'attacker', ability: 0, at: { x: 1, y: 1 } } },
      { tick: t(150), moment: { kind: 'strike', side: 'attacker', ability: 0, at: { x: 2, y: 1 } } },
      { tick: t(185), moment: { kind: 'sectorTaken', sector: 0, by: 'attacker' } },
      { tick: t(460), moment: { kind: 'sectorTaken', sector: 1, by: 'attacker' } },
    ],
  };

  it('says what broke, numbered as on the map, and why', () => {
    expect(breaks(result, map, catalog)).toEqual([
      {
        n: 1,
        sector: 'Old town',
        at: '3:05',
        why: ['2 squads broke, 1 destroyed', 'Enemy artillery hit it twice', 'Massing reported at 2:10'],
      },
      { n: 2, sector: 'Church hill', at: '7:40', why: ['1 squad broke', 'Taken without a report'] },
    ]);
  });

  it('counts only what happened since a retaken sector was last taken', () => {
    const again: MissionResult = {
      ...result,
      moments: [
        ...result.moments.slice(0, 10),
        { tick: t(200), moment: { kind: 'sectorTaken', sector: 0, by: 'defender' } },
        { tick: t(300), moment: { kind: 'sectorTaken', sector: 0, by: 'attacker' } },
      ],
    };
    expect(breaks(again, map, catalog)[1]).toEqual({ n: 2, sector: 'Old town', at: '5:00', why: ['Taken without a report'] });
  });

  it('measures the time held against the clock', () => {
    const d = debriefView(result, map, catalog);
    expect(d.mission).toBe('River town · Hold the line');
    expect(d.held).toBe(460);
    expect(d.seconds).toBe(600);
    expect(d.heldNote).toBe('2:20 short');
    expect(d.breakSeconds).toEqual([185, 460]);
    expect(d.stats.map((s) => s.label)).toEqual(['Squads lost', 'Enemy dead', 'Call-ins', 'Sectors lost']);
  });

  it('puts the start, the waves, the breaks, the reports and the end on the timeline', () => {
    expect(timeline(result, map, 'defender').map((m) => [m.time, m.label, m.kind])).toEqual([
      ['0:00', 'Assault', 'start'],
      ['1:30', 'Wave 2', 'wave'],
      ['2:10', 'Massing · Old town', 'report'],
      ['3:05', '1 Old town', 'break'],
      ['7:40', '2 Church hill', 'break'],
      ['7:40', 'Lost', 'end'],
    ]);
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
    } as unknown as Parameters<typeof missionCard>[2];
    const map = { ...testMap(['...'], ['ABC']), name: 'River town', sectors: MAP.sectors } as MapDef;
    const menu = { id: 'river-town', question: 'Where?', length: '10–20 minutes', enemy: 'Steamroller' };
    const card = missionCard('river-town', 1, { ...setup, player: 'defender', territory: { defender: ['West road', 'Church hill'], attacker: ['Old town'] }, start: { kind: 'prep', budget: 2000 }, abilities: { defender: { use: ['artillery_barrage'] } } } as typeof setup, {
      menu,
      map,
      abilityName: (id) => (id === 'artillery_barrage' ? 'Artillery barrage' : id),
      example: false,
      picture: undefined,
    });
    expect(card).toEqual({
      id: 'river-town',
      n: 1,
      name: 'Hold the line',
      map: 'River town',
      objective: 'Hold West road and Church hill for 10:00',
      question: 'Where?',
      brief: 'Hold.',
      length: '10–20 minutes',
      enemy: 'Steamroller',
      budget: 2000,
      abilities: ['Artillery barrage'],
      area: '6 × 2 m',
      picture: undefined,
      territory: ['attacker', 'defender', 'defender'],
      keep: [2, 1],
      example: false,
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
