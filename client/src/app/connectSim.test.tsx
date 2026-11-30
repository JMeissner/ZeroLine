import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Catalog, MapDef, PresentationEvent, SquadRef } from '../bridge/protocol';
import { QUIET, type Snapshot } from '../bridge/snapshot';
import { Side } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { type TestSquad, type TestWorld, testSnapshot } from '../bridge/testSnapshots';
import type { Marks } from '../render/Layer';
import { DEFAULT_VIEW, type TickEvents } from '../bridge/protocol';
import { NO_BATTLE, NO_COMMAND_POINTS, NO_SQUADS, useViewModel } from '../state/store';
import { App } from '../ui/App';
import { type Battlefield, connectSim, eventText } from './connectSim';
import { ToolHost } from './ToolHost';

const STATUS = { tick: 0, agentCount: 2, stateHash: '00ff00ff00ff00ff' };
const MAP: MapDef = {
  ...testMap(['..~~~..', '..~~~..']),
  name: 'River town',
  destructibles: [{ kind: 'bridge', name: 'Town bridge', area: { x: 1, y: 0, width: 5, height: 1 }, hp: 100 }],
};
const CATALOG: Catalog = {
  units: [
    { id: 'light_armor', name: 'Light armor', squadSize: 2, radius: 1.5, movement: 1, health: 400, armor: 1, sight: 150, weapon: 0, garrison: false, wires: false, cost: 250 },
    { id: 'rifle_squad', name: 'Rifle squad', squadSize: 10, radius: 0.4, movement: 0, health: 100, armor: 0, sight: 140, weapon: 0, garrison: true, wires: false, cost: 100 },
  ],
  weapons: [{ id: 'autocannon', name: 'Autocannon', range: 140, look: 'shell' }],
  movementClasses: [
    { id: 'foot', name: 'On foot' },
    { id: 'vehicle', name: 'Vehicle' },
  ],
  structures: [{ id: 'sandbags', name: 'Sandbag position', cost: 20, width: 4, height: 1, effect: 'ground', on: ['open'] }],
  abilities: [
    { id: 'artillery_barrage', name: 'Artillery barrage', cost: 3, cooldown: 45, target: { kind: 'area', radius: 25 }, look: 'shells', warning: 8 },
    { id: 'air_strike', name: 'Air strike', cost: 5, cooldown: 90, target: { kind: 'line', length: 100, width: 10 }, look: 'bombs', warning: 6 },
  ],
  sightGrid: { width: 4, height: 1, cellSize: 4 },
  mission: {
    player: 'defender',
    budget: 2000,
    deploy: [0],
    units: [1, 0],
    structures: [0],
    waves: 4,
    waveInterval: 90,
    abilities: {
      defender: { use: [0, 1], commandPoints: { start: 3, every: 15, max: 10 } },
      attacker: { use: [0], commandPoints: { start: 0, every: 20, max: 6 } },
    },
  },
};
const ARMOR: TestSquad = { ref: { index: 1, version: 1 }, side: Side.Attacker, unit: 0, status: 'moving', centroid: [12, 3], target: [2, 3] };
const RIFLES: TestSquad = { ref: { index: 2, version: 1 }, side: Side.Defender, unit: 1, status: 'holding', centroid: [11, 4] };

class FakeBattlefield implements Battlefield {
  readonly maps: MapDef[] = [];
  readonly received: { snapshot: Snapshot; tickMs: number }[] = [];
  readonly events: { events: readonly TickEvents[]; tick: number }[] = [];
  marks: Marks | undefined;
  get selected(): SquadRef | undefined {
    return this.marks?.squad;
  }
  addEvents(events: readonly TickEvents[], tick: number): void {
    this.events.push({ events, tick });
  }
  showMap(map: MapDef): void {
    this.maps.push(map);
  }
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.received.push({ snapshot, tickMs });
  }
  setMarks(marks: Marks): void {
    this.marks = marks;
  }
}

describe('the client wiring', () => {
  let sim: FakeSimClient;
  let battlefield: FakeBattlefield;
  let tools: ToolHost;

  beforeEach(() => {
    useViewModel.setState({
      screen: { kind: 'battle', mission: 'test' },
      objective: undefined,
      debrief: undefined,
      briefing: undefined,
      sim: { kind: 'loading' },
      fps: 0,
      zoom: 1,
      view: DEFAULT_VIEW,
      tool: { kind: 'select' },
      selection: undefined,
      squads: NO_SQUADS,
      battle: NO_BATTLE,
      events: [],
      mission: undefined,
      notice: undefined,
      news: undefined,
      intel: QUIET,
      radio: [],
      command: NO_COMMAND_POINTS,
      abilities: [],
    });
    sim = new FakeSimClient();
    battlefield = new FakeBattlefield();
    const view = useViewModel.getState();
    tools = new ToolHost(sim, MAP, view, battlefield);
    connectSim(sim, MAP, view, battlefield, (snapshot, catalog) => tools.update(snapshot, catalog));
    render(
      <App
        onSpeed={(speed) => sim.setSpeed(speed)}
        onTool={(tool) => tools.choose(tool)}
        onView={(v) => {
          sim.setView(v);
          useViewModel.getState().setView(v);
        }}
        onStart={() => sim.send([{ player: 0, order: { kind: 'startAssault' } }])}
        onChoose={() => {}}
        onToPrep={() => {}}
        onRetry={() => {}}
        onMissions={() => {}}
        onBlow={(bridge) => sim.send([{ player: 0, order: { kind: 'blow', bridge } }])}
      />,
    );
    fireEvent.click(screen.getByRole('button', { name: 'Debug' }));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  const ready = () => act(() => sim.emit({ kind: 'ready', status: STATUS, speed: 1, catalog: CATALOG }));
  const snapshot = (tick: number, events: PresentationEvent[] = [], squads = [ARMOR], world: TestWorld = {}) =>
    act(() =>
      sim.emit({
        kind: 'snapshot',
        snapshot: testSnapshot(tick, { squads, destroyed: [false], ...world }),
        speed: 1,
        tickMs: 50,
        stepMs: 0.3,
        agents: 2,
        events: events.length > 0 ? [{ tick: tick - 1, events }] : [],
      }),
    );

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
    expect(screen.getByRole('button', { name: '1x' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Blow up' })).toBeDisabled();
    expect(battlefield.maps).toEqual([]);
  });

  it('draws the map once the simulation accepted it, and names it in the badge', () => {
    ready();
    expect(battlefield.maps).toEqual([MAP]);
    expect(screen.getByTestId('sim-status')).toHaveTextContent(/^River town · tick 0 · 2 agents/);
  });

  it('shows the zoom', () => {
    ready();
    act(() => useViewModel.getState().setZoom(2.345));
    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('zoom 2.3x');
    expect(badge).toHaveAttribute('data-zoom', '2.35');
  });

  it('sends snapshots to the battlefield and shows tick, agents and squads', () => {
    ready();
    const s = testSnapshot(120, [
      { prev: [0, 0], pos: [1, 1], side: Side.Defender },
      { prev: [2, 2], pos: [3, 3], side: Side.Attacker },
    ]);
    act(() => sim.emit({ kind: 'snapshot', snapshot: s, speed: 2, tickMs: 25, stepMs: 0.3, agents: 3000, events: [] }));

    expect(battlefield.received).toEqual([{ snapshot: s, tickMs: 25 }]);
    const badge = screen.getByTestId('sim-status');
    // All living agents, not only the two the view shows.
    expect(badge).toHaveTextContent('tick 120 · 3000 agents');
    expect(badge).toHaveTextContent('step 0.30 ms');
    expect(badge).toHaveAttribute('data-tick', '120');

    snapshot(121);
    expect(screen.getByTestId('squad-counts')).toHaveTextContent('squads: 1 · moving 1 · arrived 0 · in contact 0 · pinned 0');
  });

  it('shows the speed the worker reports, and asks for a new one on click', () => {
    ready();
    expect(screen.getByRole('button', { name: '1x' })).toHaveAttribute('aria-pressed', 'true');

    fireEvent.click(screen.getByRole('button', { name: '4x' }));
    expect(sim.speeds).toEqual([4]);
    // Not pressed until the worker confirms it.
    expect(screen.getByRole('button', { name: '4x' })).toHaveAttribute('aria-pressed', 'false');

    act(() => sim.emit({ kind: 'snapshot', snapshot: testSnapshot(1), speed: 4, tickMs: 12.5, stepMs: 0, agents: 0, events: [] }));
    expect(screen.getByRole('button', { name: '4x' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('shows rejections and demolitions in the event log', () => {
    ready();
    snapshot(5, [
      {
        kind: 'commandRejected',
        reason: "Light armor can't go there: ford",
        command: { player: 0, order: { kind: 'debugMoveSquad', squad: ARMOR.ref, to: { x: 1, y: 1 } } },
      },
      { kind: 'demolished', target: 0 },
    ]);
    const log = screen.getByTestId('events');
    expect(log).toHaveTextContent("Rejected: Light armor can't go there: ford");
    expect(log).toHaveTextContent('Town bridge destroyed');
  });

  it('names a destroyed squad in the log, and keeps shots and deaths out of it', () => {
    ready();
    snapshot(5);
    snapshot(
      6,
      [
        { kind: 'shot', from: { x: 0, y: 0 }, to: { x: 1, y: 1 }, weapon: 0, side: 'defender', hit: true },
        { kind: 'killed', at: { x: 1, y: 1 }, unit: 0, side: 'attacker' },
        { kind: 'squadDestroyed', squad: ARMOR.ref, side: 'attacker', unit: 0, at: { x: 1, y: 1 } },
      ],
      [],
    );
    const log = screen.getByTestId('events');
    expect(log).toHaveTextContent('Light armor destroyed');
    expect(log.querySelectorAll('li')).toHaveLength(1);
    expect(battlefield.events.at(-1)?.tick).toBe(6);
  });

  it("logs its own side's squads breaking, rallying and taking buildings, not the enemy's", () => {
    ready();
    act(() =>
      sim.emit({
        kind: 'snapshot',
        snapshot: testSnapshot(9, { squads: [ARMOR], viewer: Side.Attacker }),
        speed: 1,
        tickMs: 50,
        stepMs: 0,
        agents: 2,
        events: [
          {
            tick: 8,
            events: [
              { kind: 'squadBroke', squad: ARMOR.ref, side: 'attacker', unit: 0, at: { x: 1, y: 1 } },
              { kind: 'squadBroke', squad: { index: 7, version: 1 }, side: 'defender', unit: 1, at: { x: 1, y: 1 } },
              { kind: 'squadRallied', squad: ARMOR.ref, side: 'attacker' },
            ],
          },
        ],
      }),
    );
    const log = screen.getByTestId('events');
    expect(Array.from(log.querySelectorAll('li')).map((li) => li.textContent)).toEqual(['Light armor broke', 'Light armor rallied']);
  });

  it('names the building a squad took', () => {
    const map: MapDef = {
      ...MAP,
      destructibles: [...MAP.destructibles, { kind: 'building', name: 'Inn', area: { x: 0, y: 0, width: 1, height: 1 }, hp: 1, capacity: 4 }],
    };
    const took: PresentationEvent = { kind: 'garrisoned', squad: ARMOR.ref, side: 'defender', building: 1 };
    expect(eventText(took, map, () => 'Rifle squad', Side.Defender)).toBe('Rifle squad took the Inn');
    expect(eventText(took, map, () => 'Rifle squad', Side.Attacker)).toBeUndefined();
    expect(eventText(took, map, () => 'Rifle squad', 'all')).toBe('Rifle squad took the Inn');
  });

  it('counts kills per side and shots over the last game second', () => {
    ready();
    const shot = { kind: 'shot', from: { x: 0, y: 0 }, to: { x: 1, y: 1 }, weapon: 0, side: 'attacker', hit: false } as const;
    snapshot(10, [shot, shot, { kind: 'killed', at: { x: 1, y: 1 }, unit: 0, side: 'defender' }]);
    const battle = screen.getByTestId('battle');
    expect(battle).toHaveTextContent('defenders: 0 seen · 1 killed');
    expect(battle).toHaveTextContent('shots/s 2');
    snapshot(40, [shot]);
    // The first two shots are more than a second old.
    expect(battle).toHaveTextContent('shots/s 1');
    expect(battle).toHaveAttribute('data-killed-defenders', '1');
  });

  it('switches the view', () => {
    ready();
    expect(screen.getByRole('button', { name: 'Defender' })).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(screen.getByRole('button', { name: 'All' }));
    expect(sim.views).toEqual([{ kind: 'all' }]);
    expect(screen.getByRole('button', { name: 'All' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Defender' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('drops the selection when the squad disappears', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    act(() => tools.pointerDown({ x: 11, y: 4 }));
    expect(battlefield.selected).toEqual(RIFLES.ref);
    snapshot(2, [], []);
    expect(battlefield.selected).toBeUndefined();
    expect(screen.queryByTestId('selection')).toBeNull();
  });

  it('selects an own squad and advances it with a click on open ground', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    act(() => tools.pointerDown({ x: 11, y: 4 }));
    expect(screen.getByTestId('selection')).toHaveTextContent('Rifle squad · defender · holding · 1/10 · morale 1.00 · suppression 0.00');
    expect(battlefield.selected).toEqual(RIFLES.ref);

    act(() => tools.pointerDown({ x: 30, y: 30 }));
    act(() => tools.pointerUp({ x: 30, y: 30 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'advance', squad: RIFLES.ref, to: { x: 30, y: 30 } } }]);

    act(() => tools.key('Escape'));
    expect(screen.queryByTestId('selection')).toBeNull();
    expect(battlefield.selected).toBeUndefined();
  });

  it('blows up the bridge under a click, and switching tools drops the selection', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    act(() => tools.pointerDown({ x: 11, y: 4 }));
    fireEvent.click(screen.getByRole('button', { name: 'Blow up' }));
    expect(battlefield.selected).toBeUndefined();

    act(() => tools.pointerDown({ x: 5, y: 1 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'debugDemolish', target: 0 } }]);
  });

  it('shows the prep panel in prep: the budget, the palette (dimmed when too dear) and the start button', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep', budget: 200, viewer: Side.Defender });
    expect(screen.getByTestId('budget')).toHaveTextContent('Budget 200 / 2,000');
    expect(screen.getByRole('button', { name: /Rifle squad/ })).toBeEnabled();
    expect(screen.getByRole('button', { name: /Light armor/ })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: /Sandbag position/ }));
    expect(screen.getByRole('button', { name: /Sandbag position/ })).toHaveAttribute('aria-pressed', 'true');
    expect(useViewModel.getState().tool).toEqual({ kind: 'build', structure: 0, turned: false });
    fireEvent.click(screen.getByRole('button', { name: 'Start assault' }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'startAssault' } }]);
    expect(screen.queryByTestId('assault-bar')).toBeNull();

    // The sim says the assault started: the panel goes, the bar counts from the start.
    snapshot(21, [{ kind: 'assaultStarted' }], [], { phase: 'assault', budget: 200, viewer: Side.Defender });
    expect(screen.queryByTestId('prep-panel')).toBeNull();
    snapshot(20 + 20 * 151, [], [], { phase: 'assault', budget: 200, viewer: Side.Defender });
    expect(screen.getByTestId('assault-bar')).toHaveTextContent('Assault 02:31');
  });

  it("shows why the player's last order was refused, for four seconds", () => {
    vi.useFakeTimers();
    ready();
    const refused = (reason: string): PresentationEvent => ({
      kind: 'commandRejected',
      reason,
      command: { player: 0, order: { kind: 'startAssault' } },
    });
    snapshot(1, [refused('Outside your deployment area'), refused('Not enough budget: needs 100, 30 left')], [], {
      phase: 'prep',
      budget: 30,
    });
    expect(screen.getByTestId('notice')).toHaveTextContent('Not enough budget: needs 100, 30 left');
    act(() => vi.advanceTimersByTime(3900));
    expect(screen.getByTestId('notice')).toHaveTextContent('Not enough budget');
    act(() => vi.advanceTimersByTime(200));
    expect(screen.getByTestId('notice')).not.toHaveTextContent('Not enough budget');
  });

  it('a battle that starts in the assault has no prep panel', () => {
    ready();
    snapshot(40);
    expect(screen.queryByTestId('prep-panel')).toBeNull();
    expect(screen.getByTestId('assault-bar')).toHaveTextContent('Assault 00:02');
  });

  it('shows the waves, the countdown and the momentum in the assault bar', () => {
    ready();
    const held = { holder: Side.Defender, capture: 0, contested: false, supplied: true, forward: false };
    snapshot(40, [], [], { sectors: [held], momentum: 0, waves: { arrived: 2, total: 4, nextInTicks: 960 } });
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Assault 00:02 · Wave 2/4 · next 0:48');
    expect(screen.getByTestId('momentum')).toHaveAttribute('data-momentum', '0');
    expect(screen.getByRole('meter', { name: 'Momentum' })).toHaveAttribute('aria-valuenow', '0');
    // A sector falls: the countdown jumps, the meter rises and pulses.
    snapshot(41, [], [], { sectors: [held], momentum: 0.25, waves: { arrived: 2, total: 4, nextInTicks: 760 } });
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Wave 2/4 · next 0:38');
    expect(screen.getByTestId('momentum')).toHaveAttribute('data-momentum', '25');
    expect(screen.getByTestId('momentum')).toHaveClass('rising');
    // The last wave in: no countdown.
    snapshot(42, [], [], { sectors: [held], momentum: 0.25, waves: { arrived: 4, total: 4, nextInTicks: undefined } });
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Wave 4/4');
    expect(screen.getByTestId('assault-clock')).not.toHaveTextContent('next');
  });

  it('tells the front moving in the assault bar, for four seconds', () => {
    vi.useFakeTimers();
    ready();
    const sector = (holder: Side) => ({ holder, capture: 0, contested: false, supplied: true, forward: false });
    const world: TestWorld = { viewer: Side.Defender, sectors: [sector(Side.Defender)] };
    snapshot(40, [], [], world);
    snapshot(60, [{ kind: 'sectorTaken', sector: 0, by: 'attacker' }], [], { ...world, sectors: [sector(Side.Attacker)] });
    expect(screen.getByTestId('news')).toHaveTextContent('Sector A lost');
    act(() => vi.advanceTimersByTime(4100));
    expect(screen.queryByTestId('news')).toBeNull();
    snapshot(80, [{ kind: 'sectorTaken', sector: 0, by: 'defender' }], [], world);
    expect(screen.getByTestId('news')).toHaveTextContent('Sector A retaken');
    snapshot(81, [{ kind: 'waveArrived', wave: 1 }], [], world);
    expect(screen.getByTestId('news')).toHaveTextContent('Wave 2 arrived');
    // And in the panel's event log.
    expect(screen.getByTestId('events')).toHaveTextContent('Sector A retaken');
  });

  it("puts the enemy commander's reports on the radio line, newest first, three at most", () => {
    vi.useFakeTimers();
    ready();
    const at = { x: 10, y: 2 };
    snapshot(40, [{ kind: 'intel', report: { kind: 'massing', sector: 0, at, armor: true } }], [], {
      intel: { kind: 'massing', sector: 0, at, armor: true },
    });
    expect(useViewModel.getState().intel).toEqual({ kind: 'massing', sector: 0, at, armor: true });
    const radio = () => screen.getAllByRole('listitem').map((li) => li.textContent);
    expect(radio()).toEqual(['00:01 Enemy armor massing opposite Sector A']);
    expect(screen.getAllByRole('listitem')[0]).toHaveClass('fresh');
    act(() => vi.advanceTimersByTime(4100));
    expect(screen.getAllByRole('listitem')[0]).not.toHaveClass('fresh');
    snapshot(1240, [{ kind: 'intel', report: { kind: 'attacking', sector: 0 } }]);
    snapshot(1640, [
      { kind: 'intel', report: { kind: 'reserveCommitted', sector: 0 } },
      { kind: 'intel', report: { kind: 'regrouping' } },
    ]);
    expect(radio()).toEqual([
      '01:21 Enemy regrouping',
      '01:21 Enemy reserves moving up to Sector A',
      '01:01 Enemy attacking Sector A',
    ]);
    expect(screen.getAllByRole('listitem')[0]).toHaveClass('fresh');
    expect(screen.getAllByRole('listitem')[2]).toHaveClass('older');
    // Not in the event log.
    expect(screen.getByTestId('events')).not.toHaveTextContent('Enemy');
  });

  it("puts the enemy's strikes on the radio line, not the player's own", () => {
    ready();
    snapshot(40, [
      { kind: 'strikeCalled', side: 'attacker', ability: 0, at: { x: 3, y: 2 } },
      { kind: 'strikeCalled', side: 'defender', ability: 1, at: { x: 3, y: 2 } },
    ]);
    const radio = screen.getAllByRole('listitem').map((li) => li.textContent);
    expect(radio).toEqual(['00:01 Enemy artillery on Sector A']);
  });

  const assault = (tick: number, world: TestWorld = {}) =>
    snapshot(tick, [], [], {
      command: { points: 4, max: 10, progress: 0.5 },
      abilities: [
        { def: 0, readyInTicks: 0 },
        { def: 1, readyInTicks: 245 },
      ],
      ...world,
    });

  it('shows the command points and the abilities in the assault: cost, cooldown, dimmed when too dear', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep' });
    expect(screen.queryByTestId('ability-bar')).toBeNull();
    assault(2);
    const bar = screen.getByTestId('ability-bar');
    expect(bar).toHaveAttribute('data-points', '4');
    expect(bar).toHaveTextContent('CP 4/10');
    const barrage = screen.getByRole('button', { name: /Artillery barrage/ });
    const air = screen.getByRole('button', { name: /Air strike/ });
    expect(barrage).toHaveTextContent('1Artillery barrage3');
    expect(barrage).not.toHaveClass('unaffordable');
    expect(air).toHaveClass('unaffordable');
    expect(air).toHaveClass('cooling');
    expect(air).toHaveTextContent('0:13');
  });

  it('aims an ability: the hotkey picks it, a click casts it, and the tool goes back to selecting', () => {
    ready();
    assault(2);
    act(() => tools.key('1'));
    expect(screen.getByRole('button', { name: /Artillery barrage/ })).toHaveAttribute('aria-pressed', 'true');
    act(() => tools.pointerMove({ x: 9, y: 2 }));
    expect(battlefield.marks?.shape).toEqual({ kind: 'circle', center: { x: 9, y: 2 }, radius: 25, blocked: false });
    act(() => tools.pointerDown({ x: 9, y: 2 }));
    expect(sim.sent).toEqual([
      { player: 0, order: { kind: 'useAbility', ability: 0, target: { kind: 'point', at: { x: 9, y: 2 } } } },
    ]);
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
    // Escape and a right click put it away without a cast.
    act(() => tools.key('1'));
    act(() => tools.key('Escape'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
    act(() => tools.key('1'));
    act(() => tools.rightClick());
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
    // The bar's button picks it too; there's no ability 3.
    fireEvent.click(screen.getByRole('button', { name: /Air strike/ }));
    expect(useViewModel.getState().tool).toEqual({ kind: 'ability', ability: 1 });
    act(() => tools.key('3'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'ability', ability: 1 });
  });

  it('ignores the ability hotkeys in prep', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep' });
    act(() => tools.key('1'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
  });

  it("logs a command of the commander's the sim rejected to the console, in dev", () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    ready();
    const command = { player: 0, order: { kind: 'startAssault' } } as const;
    snapshot(40, [{ kind: 'commanderRejected', reason: 'Not your squad', command }]);
    expect(warn).toHaveBeenCalledWith("The enemy commander's command was rejected: Not your squad", command);
    expect(screen.getByTestId('events')).not.toHaveTextContent('Not your squad');
    warn.mockRestore();
  });

  it('shows the reason when the simulation fails, and draws no map', () => {
    act(() => sim.emit({ kind: 'error', message: 'map: terrain row 4 has 318 cells, expected 320' }));

    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('failed: map: terrain row 4 has 318 cells, expected 320');
    expect(badge).toHaveAttribute('data-state', 'failed');
    expect(battlefield.maps).toEqual([]);
  });
});
