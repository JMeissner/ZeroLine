import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Defense, MissionSetup } from '../bridge/protocol';
import type { Screen } from '../state/store';
import { Flow, withDefense } from './flow';

const MISSION = {
  player: 'defender',
  home: { defender: { x: 1, y: 1 }, attacker: { x: 9, y: 1 } },
  territory: { defender: ['A'], attacker: ['B'] },
  objective: { kind: 'holdTheLine', keep: ['A'], seconds: 60 },
  start: { kind: 'prep', budget: 100, deploy: ['A'], units: [], structures: [] },
} as unknown as MissionSetup;
const DEBUG = { ...MISSION, objective: undefined, start: { kind: 'assault', squads: [] } } as unknown as MissionSetup;
const DEFENSE: Defense = { zones: [{ area: { x: 1, y: 1, width: 2, height: 4 } }], squads: [], structures: [] };

describe('the screen flow', () => {
  let sim: FakeSimClient;
  let screens: Screen[];
  let views: string[];
  let debriefs: number;
  let resets: number;
  let flow: Flow;

  beforeEach(() => {
    sim = new FakeSimClient();
    screens = [];
    views = [];
    debriefs = 0;
    resets = 0;
    flow = new Flow({
      sim,
      view: {
        setScreen: (s) => screens.push(s),
        setView: (v) => views.push(v.kind === 'all' ? 'all' : v.side),
        setDebrief: () => (debriefs += 1),
      },
      missions: { town: MISSION, debug: DEBUG },
      onReset: () => (resets += 1),
    });
  });

  it('opens the list, or the named mission: its briefing, or a debug battle', () => {
    flow.open(undefined);
    expect(screens.at(-1)).toEqual({ kind: 'missions' });
    flow.open('town');
    expect(screens.at(-1)).toEqual({ kind: 'briefing', mission: 'town' });
    flow.open('debug');
    expect(screens.at(-1)).toEqual({ kind: 'battle', mission: 'debug' });
    flow.open('nowhere');
    expect(screens.at(-1)).toEqual({ kind: 'missions' });
    expect(sim.restarts).toEqual([]);
  });

  it('missions → briefing → battle → debrief → retry with the last defense → missions', () => {
    flow.open(undefined);
    flow.choose('town');
    expect(sim.restarts).toEqual([MISSION]);
    expect(screens.at(-1)).toEqual({ kind: 'briefing', mission: 'town' });
    flow.toPrep();
    expect(screens.at(-1)).toEqual({ kind: 'battle', mission: 'town' });
    flow.defenseReported(DEFENSE);
    flow.resolved();
    expect(screens.at(-1)).toEqual({ kind: 'debrief', mission: 'town' });
    // The fog lifts for the debrief.
    expect(sim.views.at(-1)).toEqual({ kind: 'all' });
    expect(views.at(-1)).toBe('all');
    flow.retry();
    expect(screens.at(-1)).toEqual({ kind: 'battle', mission: 'town' });
    expect(sim.restarts.at(-1)).toEqual(withDefense(MISSION, DEFENSE));
    expect(sim.restarts.at(-1)?.start).toMatchObject({ kind: 'prep', defense: DEFENSE });
    expect(views.at(-1)).toBe('defender');
    expect(resets).toBe(2);
    expect(debriefs).toBe(2);
    flow.toMissions();
    expect(screens.at(-1)).toEqual({ kind: 'missions' });
  });

  it('restarts in the battle the same way, and a new mission forgets the old defense', () => {
    flow.choose('town');
    flow.toPrep();
    flow.defenseReported(DEFENSE);
    flow.retry();
    expect(sim.restarts.at(-1)?.start).toMatchObject({ defense: DEFENSE });
    flow.choose('town');
    expect(sim.restarts.at(-1)).toEqual(MISSION);
  });

  it('ignores a result outside the battle', () => {
    flow.open(undefined);
    flow.resolved();
    expect(screens.at(-1)).toEqual({ kind: 'missions' });
  });
});
