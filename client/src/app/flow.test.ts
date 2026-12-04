import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Defense, MissionResult, MissionSetup, Tier } from '../bridge/protocol';
import type { MissionId, Screen } from '../state/store';
import { clockRuns, Flow, withDefense } from './flow';

const MISSION = {
  player: 'defender',
  home: { defender: { x: 1, y: 1 }, attacker: { x: 9, y: 1 } },
  territory: { defender: ['A'], attacker: ['B'] },
  objective: { kind: 'holdTheLine', keep: ['A'], seconds: 60 },
  start: { kind: 'prep', budget: 100, deploy: ['A'], units: [], structures: [] },
} as unknown as MissionSetup;
const DEBUG = { ...MISSION, objective: undefined, start: { kind: 'assault', squads: [] } } as unknown as MissionSetup;
const DEFENSE: Defense = { zones: [{ area: { x: 1, y: 1, width: 2, height: 4 } }], squads: [], structures: [] };
const EXAMPLE: Defense = { zones: [{ area: { x: 2, y: 2, width: 2, height: 2 } }] };
const START = { player: 0, order: { kind: 'startAssault' } };

const won = (tier: Tier) => ({ card: { terms: [], total: 1, tier } }) as unknown as MissionResult;

describe('the screen flow', () => {
  let sim: FakeSimClient;
  let screens: Screen[];
  let views: string[];
  let suspended: (MissionId | undefined)[];
  let highlights: (MissionId | undefined)[];
  let medals: [MissionId, Tier][];
  let resets: MissionSetup[];
  let quits: number;
  let tutorials: string[];
  let seed: bigint;
  let flow: Flow;
  const screen = () => screens.at(-1);

  beforeEach(() => {
    sim = new FakeSimClient();
    screens = [];
    views = [];
    suspended = [];
    highlights = [];
    medals = [];
    resets = [];
    quits = 0;
    tutorials = [];
    seed = 0n;
    flow = new Flow({
      sim,
      view: {
        setScreen: (s) => screens.push(s),
        setView: (v) => views.push(v.kind === 'all' ? 'all' : v.side),
        setDebrief: () => {},
        setSuspended: (m) => suspended.push(m),
        setHighlight: (m) => highlights.push(m),
      },
      missions: { town: MISSION, bridges: MISSION, debug: DEBUG },
      listed: ['town', 'bridges'],
      examples: { town: EXAMPLE },
      seed: () => (seed += 1n),
      onReset: (setup) => resets.push(setup),
      onMedal: (mission, tier) => medals.push([mission, tier]),
      onQuit: () => (quits += 1),
      tutorial: { mission: 'town', seed: 42n },
      onTutorial: (event) => tutorials.push(event),
    });
  });

  /** Title → town's briefing → prep. */
  const toBattle = () => {
    flow.open(undefined);
    flow.choose('town');
    flow.toPrep();
  };

  it('opens on the title, or the named mission: its briefing, or a debug battle', () => {
    flow.open(undefined);
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    flow.open('town');
    expect(screen()).toEqual({ kind: 'briefing', mission: 'town' });
    flow.open('debug');
    expect(screen()).toEqual({ kind: 'battle', mission: 'debug', mode: 'mission', overlay: 'none' });
    flow.open('nowhere');
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    expect(sim.restarts).toEqual([]);
  });

  it('title → missions → back; settings and back; quit only from the title', () => {
    flow.open(undefined);
    flow.toMissions();
    expect(screen()).toEqual({ kind: 'missions' });
    flow.toTitle();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    flow.settings();
    expect(screen()).toEqual({ kind: 'title', overlay: 'settings' });
    flow.closeSettings();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    flow.quit();
    expect(quits).toBe(1);
    flow.toMissions();
    flow.quit();
    expect(quits).toBe(1);
  });

  it('missions → play → briefing (the battle built behind it) → prep; the briefing goes back to missions', () => {
    flow.open(undefined);
    flow.toMissions();
    flow.choose('town');
    expect(sim.restarts).toEqual([MISSION]);
    expect(resets).toEqual([MISSION]);
    expect(screen()).toEqual({ kind: 'briefing', mission: 'town' });
    flow.toMissions();
    expect(screen()).toEqual({ kind: 'missions' });
    flow.choose('town');
    flow.toPrep();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
  });

  it('pauses the clock behind every menu and runs it in the battle, briefing and debrief', () => {
    flow.open(undefined);
    expect(sim.pauses).toEqual([true]);
    flow.choose('town');
    expect(sim.pauses).toEqual([true, false]);
    flow.toPrep();
    flow.pause();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'pause' });
    flow.settings();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'settings' });
    expect(sim.pauses).toEqual([true, false, true]);
    flow.closeSettings();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'pause' });
    flow.resume();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
    expect(sim.pauses).toEqual([true, false, true, false]);
    expect(clockRuns({ kind: 'debrief', mission: 'town', mode: 'mission' })).toBe(true);
    expect(clockRuns({ kind: 'missions' })).toBe(false);
  });

  it('the radio log opens over the running battle and closes again', () => {
    toBattle();
    flow.toggleRadioLog();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'radioLog' });
    expect(sim.pauses.at(-1)).toBe(false);
    flow.toggleRadioLog();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
    flow.toggleRadioLog();
    flow.pause();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'pause' });
  });

  it('quit to title keeps the battle, and Continue shows it paused', () => {
    toBattle();
    flow.pause();
    flow.toTitle();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    expect(suspended.at(-1)).toBe('town');
    expect(sim.restarts).toHaveLength(1);
    flow.continue();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'pause' });
    expect(sim.pauses.at(-1)).toBe(true);
    expect(sim.restarts).toHaveLength(1);
    flow.resume();
    expect(sim.pauses.at(-1)).toBe(false);
  });

  it('choosing a mission clears the suspended battle; quit to missions discards it', () => {
    toBattle();
    flow.pause();
    flow.toTitle();
    flow.toMissions();
    expect(suspended.at(-1)).toBe('town');
    flow.choose('bridges');
    expect(suspended.at(-1)).toBeUndefined();
    flow.toPrep();
    flow.pause();
    flow.toMissions();
    expect(screen()).toEqual({ kind: 'missions' });
    expect(suspended.at(-1)).toBeUndefined();
    flow.toTitle();
    flow.continue();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
  });

  it('every battle gets its own seed, a restart too', () => {
    toBattle();
    flow.pause();
    flow.retry();
    flow.pause();
    flow.toMissions();
    flow.choose('bridges');
    expect(sim.restartSeeds).toEqual([1n, 2n, 3n]);
  });

  it('restart from the pause menu: prep with the last defense', () => {
    toBattle();
    flow.defenseReported(DEFENSE);
    flow.pause();
    flow.retry();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
    expect(sim.restarts.at(-1)).toEqual(withDefense(MISSION, DEFENSE));
    expect(sim.pauses.at(-1)).toBe(false);
  });

  it('resolved → debrief with the fog lifted; a win keeps its medal, a loss keeps none', () => {
    toBattle();
    flow.resolved({} as MissionResult);
    expect(screen()).toEqual({ kind: 'debrief', mission: 'town', mode: 'mission' });
    expect(sim.views.at(-1)).toEqual({ kind: 'all' });
    expect(views.at(-1)).toBe('all');
    expect(medals).toEqual([]);
    flow.retry();
    flow.resolved(won('silver'));
    expect(medals).toEqual([['town', 'silver']]);
  });

  it('debrief: Try again is the assault at once, with the same defense; Change the defense is prep', () => {
    toBattle();
    flow.defenseReported(DEFENSE);
    flow.resolved({} as MissionResult);
    flow.tryAgain();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
    expect(sim.restarts.at(-1)?.start).toMatchObject({ kind: 'prep', defense: DEFENSE });
    expect(sim.sent).toEqual([START]);
    expect(views.at(-1)).toBe('defender');
    flow.resolved({} as MissionResult);
    flow.retry();
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
    expect(sim.restarts.at(-1)?.start).toMatchObject({ defense: DEFENSE });
    expect(sim.sent).toEqual([START]);
    flow.resolved({} as MissionResult);
    flow.toMissions();
    expect(screen()).toEqual({ kind: 'missions' });
  });

  it('a new mission forgets the old defense', () => {
    toBattle();
    flow.defenseReported(DEFENSE);
    flow.choose('town');
    expect(sim.restarts.at(-1)).toEqual(MISSION);
  });

  it('loads the example defense, and Clear starts prep empty', () => {
    toBattle();
    flow.loadExample();
    expect(sim.restarts.at(-1)).toEqual(withDefense(MISSION, EXAMPLE));
    flow.loadDefense(undefined);
    expect(sim.restarts.at(-1)).toEqual(MISSION);
    expect(screen()).toEqual({ kind: 'battle', mission: 'town', mode: 'mission', overlay: 'none' });
  });

  it('moves the highlighted card and plays it', () => {
    flow.open(undefined);
    flow.toMissions();
    flow.moveHighlight(1);
    expect(highlights.at(-1)).toBe('town');
    flow.moveHighlight(1);
    expect(highlights.at(-1)).toBe('bridges');
    flow.moveHighlight(1);
    expect(highlights.at(-1)).toBe('town');
    flow.moveHighlight(-1);
    flow.playHighlighted();
    expect(screen()).toEqual({ kind: 'briefing', mission: 'bridges' });
  });

  it('back to title after a failure keeps nothing', () => {
    toBattle();
    flow.recover();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    expect(suspended.at(-1)).toBeUndefined();
  });

  it('ignores a result outside the battle', () => {
    flow.open(undefined);
    flow.resolved();
    expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
  });

  describe('the tutorial', () => {
    const TUTORIAL: Screen = { kind: 'battle', mission: 'town', mode: 'tutorial', overlay: 'none' };

    it('starts on its own seed, straight in prep without a briefing', () => {
      flow.open(undefined);
      flow.startTutorial();
      expect(screen()).toEqual(TUTORIAL);
      expect(sim.restartSeeds.at(-1)).toBe(42n);
      expect(tutorials).toEqual(['started']);
      expect(sim.pauses.at(-1)).toBe(false);
    });

    it('holds the clock while a card is up, and a menu over it keeps it stopped', () => {
      flow.open(undefined);
      flow.startTutorial();
      flow.hold(true);
      expect(sim.pauses.at(-1)).toBe(true);
      flow.pause();
      flow.hold(false);
      expect(sim.pauses.at(-1)).toBe(true);
      flow.resume();
      expect(sim.pauses.at(-1)).toBe(false);
      flow.hold(true);
      flow.pause();
      flow.resume();
      expect(sim.pauses.at(-1)).toBe(true);
    });

    it('is not kept by Quit to title, and Restart starts it again', () => {
      flow.open(undefined);
      flow.startTutorial();
      flow.pause();
      flow.retry();
      expect(screen()).toEqual(TUTORIAL);
      expect(tutorials).toEqual(['started', 'started']);
      flow.hold(true);
      flow.pause();
      flow.toTitle();
      expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
      expect(suspended.at(-1)).toBeUndefined();
      expect(tutorials.at(-1)).toBe('ended');
      expect(sim.pauses.at(-1)).toBe(true);
      flow.continue();
      expect(screen()).toEqual({ kind: 'title', overlay: 'none' });
    });

    it('ends on its debrief, which offers the next mission but no Try again', () => {
      flow.open(undefined);
      flow.startTutorial();
      flow.resolved(won('bronze'));
      expect(screen()).toEqual({ kind: 'debrief', mission: 'town', mode: 'tutorial' });
      const restarts = sim.restarts.length;
      flow.tryAgain();
      expect(sim.restarts.length).toBe(restarts);
      flow.choose('bridges');
      expect(screen()).toEqual({ kind: 'briefing', mission: 'bridges' });
      expect(tutorials.at(-1)).toBe('ended');
    });

    it('keeps the example and Clear out of it', () => {
      flow.open(undefined);
      flow.startTutorial();
      const restarts = sim.restarts.length;
      flow.loadExample();
      flow.loadDefense(undefined);
      expect(sim.restarts.length).toBe(restarts);
    });
  });
});
