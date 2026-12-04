// Test helpers for the tutorial: a small map, mission and content, a script on them, and
// facts where nothing happens.
import type { MapDef, MissionSetup } from '../../bridge/protocol';
import { QUIET } from '../../bridge/snapshot';
import { testMap } from '../../bridge/testMaps';
import type { TutorialFacts } from './facts';
import type { ScriptContext } from './script';

/** Two sectors side by side (A west, B east), 20 × 4 cells, with a bridge and a building. */
export function tutorialMap(): MapDef {
  const map = testMap(['....................', '....................', '....................', '....................'], [
    'AAAAAAAAAABBBBBBBBBB',
    'AAAAAAAAAABBBBBBBBBB',
    'AAAAAAAAAABBBBBBBBBB',
    'AAAAAAAAAABBBBBBBBBB',
  ]);
  return {
    ...map,
    destructibles: [
      { kind: 'bridge', name: 'Old bridge', area: { x: 9, y: 1, width: 2, height: 2 }, hp: 100 },
      { kind: 'building', name: 'Barn', area: { x: 2, y: 1, width: 2, height: 2 }, hp: 100, capacity: 4 },
    ],
  };
}

export const MISSION = {
  player: 'defender',
  home: { defender: { x: 1, y: 1 }, attacker: { x: 39, y: 1 } },
  territory: { defender: ['Sector A'], attacker: ['Sector B'] },
  abilities: { defender: { use: ['artillery_barrage'], commandPoints: { start: 3, every: 30, max: 6 } } },
  start: { kind: 'prep', budget: 500, deploy: ['Sector A'], units: ['rifle_squad', 'engineers'], structures: ['sandbags'] },
} as unknown as MissionSetup;

export function context(): ScriptContext {
  return {
    content: {
      units: [{ id: 'rifle_squad' }, { id: 'mg_team' }, { id: 'engineers' }],
      structures: [{ id: 'sandbags' }],
      abilities: [{ id: 'artillery_barrage', cost: 3 }, { id: 'air_strike', cost: 5 }],
    },
    map: tutorialMap(),
    missions: { lesson: MISSION, next: MISSION },
  };
}

/** A script with one step of each kind the runner treats differently. */
export function script(): Record<string, unknown> {
  return {
    mission: 'lesson',
    seed: 7,
    next: 'next',
    steps: {
      prep: [
        { id: 'hello', text: 'Hello.', act: 'read' },
        {
          id: 'rifle',
          text: 'Place a rifle squad in A.',
          show: [{ kind: 'ui', anchor: 'palette.rifle_squad' }, { kind: 'sectors', sectors: ['Sector A'] }],
          act: { kind: 'do', order: { kind: 'deploy', unit: 'rifle_squad', in: 'Sector A' }, hint: 'Drag a zone in A.' },
        },
        { id: 'go', text: 'Start.', act: { kind: 'do', order: { kind: 'startAssault' }, others: 'pass', hint: 'Start it.' } },
      ],
      assault: [
        { id: 'wait', text: 'Watch.', act: 'read', then: { until: { kind: 'sectorTaken', by: 'attacker' }, max: 10, watch: 2 } },
        { id: 'lost', text: 'You lost it.', when: { kind: 'sectorLost' }, show: [{ kind: 'lost' }], act: 'read' },
        {
          id: 'barrage',
          text: 'Shell them.',
          act: { kind: 'do', order: { kind: 'useAbility', ability: 'artillery_barrage' }, hint: 'Pick the barrage.' },
          then: { until: { kind: 'impacts' }, max: 5 },
        },
        { id: 'rest', text: 'Yours.', act: 'read', then: { until: { kind: 'resolved' }, max: 30, pace: 'player' } },
      ],
      debrief: [
        { id: 'medal', text: 'Your medal.', show: [{ kind: 'ui', anchor: 'medal' }], act: 'read' },
        { id: 'end', text: 'Next.', show: [{ kind: 'ui', anchor: 'next' }], act: 'end' },
      ],
    },
  };
}

/** Facts where nothing happens: prep at `tick`, no squads, nothing lost. */
export function quiet(tick: number, phase: TutorialFacts['phase'] = 'prep'): TutorialFacts {
  return { tick, phase, intel: QUIET, squads: [], zones: [], lost: [], lastLost: undefined, taken: [], strikes: [], wired: [], rejected: [] };
}
