// @vitest-environment jsdom
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Catalog, MapDef, PresentationEvent, SquadRef } from '../bridge/protocol';
import { NO_SUPPLIES, QUIET, type Snapshot } from '../bridge/snapshot';
import { Side } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { type TestSquad, type TestStructure, type TestWorld, testSnapshot } from '../bridge/testSnapshots';
import type { Marks } from '../render/Layer';
import { DEFAULT_VIEW, type TickEvents } from '../bridge/protocol';
import { NO_BATTLE, NO_FRAME_VIEW, NO_SQUADS, useViewModel } from '../state/store';
import { App, type UiActions } from '../ui/App';
import { type Battlefield, connectSim, eventText } from './connectSim';
import { ToolHost } from './ToolHost';

const STATUS = { tick: 0, agentCount: 2, stateHash: '00ff00ff00ff00ff' };
const RUNNING = { kind: 'running', speed: 1 } as const;

/** Every UI action as a no-op, but for `overrides`. */
function testActions(overrides: Partial<UiActions>): UiActions {
  const none = () => {};
  return new Proxy(overrides as UiActions, { get: (target, key: string) => target[key as keyof UiActions] ?? none });
}
const MAP: MapDef = {
  ...testMap(['..~~~..', '..~~~..']),
  name: 'River town',
  destructibles: [{ kind: 'bridge', name: 'Town bridge', area: { x: 1, y: 0, width: 5, height: 1 }, hp: 100 }],
};
const CATALOG: Catalog = {
  units: [
    { id: 'apc', name: 'APC', squadSize: 2, radius: 1.5, movement: 1, health: 400, armor: 1, sight: 150, weapon: 0, garrison: false, wires: false, builds: false, mobility: { kind: 'mobile' }, crew: { kind: 'all' }, cost: 250, recruitCooldown: 10, speed: 1.4, nerve: 1, role: '', strong: [], weak: [] },
    { id: 'rifle_squad', name: 'Rifle squad', squadSize: 10, radius: 0.4, movement: 0, health: 100, armor: 0, sight: 140, weapon: 0, garrison: true, wires: false, builds: false, mobility: { kind: 'mobile' }, crew: { kind: 'all' }, cost: 100, recruitCooldown: 10, speed: 1.4, nerve: 1, role: '', strong: [], weak: [] },
  ],
  weapons: [{ id: 'autocannon', name: 'Autocannon', range: 140, look: 'shell', damage: 60, interval: 1, penetration: 1, calibre: 'explosive', suppression: 0.15, picks: 'nearest', trajectory: { kind: 'direct' }, setUp: 0 }],
  movementClasses: [
    { id: 'foot', name: 'On foot' },
    { id: 'vehicle', name: 'Vehicle' },
  ],
  structures: [{ id: 'sandbags', name: 'Sandbag position', cost: 5, shape: { kind: 'line', length: { min: 2, default: 4, max: 30 } }, effect: { kind: 'ground', hp: 100 }, on: ['open'], role: '' },
    { id: 'command_post', name: 'Command post', cost: 0, shape: { kind: 'fixed', width: 1, height: 1 }, effect: { kind: 'ground', hp: 3000 }, on: ['open'], role: '', base: 'command' },
  ],
  abilities: [
    { id: 'artillery_barrage', name: 'Artillery barrage', cooldown: 45, target: { kind: 'area', radius: 25 }, look: 'shells', warning: 8, impacts: 16, revealSeconds: 0, stationSeconds: 0, approach: { kind: 'none' } },
    { id: 'air_strike', name: 'Air strike', cooldown: 90, target: { kind: 'line', length: 100, width: 10 }, look: 'bombs', warning: 6, impacts: 16, revealSeconds: 0, stationSeconds: 0, approach: { kind: 'none' } },
  ],
  aircraft: [],
  sightGrid: { width: 4, height: 1, cellSize: 4 },
  mission: {
    player: 'defender',
    budget: 2000,
    deploy: [0],
    units: [1, 0],
    structures: [0],
    limits: [],
    unitLimits: [],
    maxSquads: 60,
    waves: 4,
    waveInterval: 90,
    abilities: {
      defender: { use: [0, 1], airEntries: [] },
      attacker: { use: [0], airEntries: [] },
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
    return this.marks?.squads[0];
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
  zoom(): number | undefined {
    return undefined;
  }
}

describe('the client wiring', () => {
  let sim: FakeSimClient;
  let battlefield: FakeBattlefield;
  let tools: ToolHost;
  /** The events the snapshot listener heard, and how often the sim was ready. */
  let heard: PresentationEvent[];
  let readies: number;

  beforeEach(() => {
    heard = [];
    readies = 0;
    useViewModel.setState({
      screen: { kind: 'battle', mission: 'test', mode: 'mission', overlay: 'none' },
      objective: undefined,
      debrief: undefined,
      briefing: undefined,
      sim: { kind: 'loading' },
      frame: NO_FRAME_VIEW,
      zoom: 1,
      view: DEFAULT_VIEW,
      tool: { kind: 'select' },
      selection: undefined,
      squads: NO_SQUADS,
      battle: NO_BATTLE,
      events: [],
      mission: undefined,
      sectors: [],
      notice: undefined,
      intel: QUIET,
      radio: [],
      supplies: NO_SUPPLIES,
      recruits: [],
      recruitPanel: 'hidden',
      abilities: [],
      picture: undefined,
      debugPanel: 'shown',
    });
    sim = new FakeSimClient();
    battlefield = new FakeBattlefield();
    const view = useViewModel.getState();
    tools = new ToolHost(sim, MAP, view, battlefield);
    connectSim(
      sim,
      MAP,
      view,
      battlefield,
      (snapshot, catalog, events) => {
        tools.update(snapshot, catalog);
        heard.push(...events.flatMap((e) => e.events));
      },
      { onReady: () => (readies += 1) },
    );
    const actions = testActions({
      onSpeed: (speed) => sim.setSpeed(speed),
      onTool: (tool) => tools.choose(tool),
      onView: (v) => {
        sim.setView(v);
        useViewModel.getState().setView(v);
      },
      onStart: () => sim.send([{ player: 0, order: { kind: 'startAssault' } }]),
      onBlow: (bridge) => sim.send([{ player: 0, order: { kind: 'blow', bridge } }]),
      onHold: () => tools.hold(),
      onArm: (order) => tools.arm(order),
      onRecruit: () => useViewModel.getState().setRecruitPanel(useViewModel.getState().recruitPanel === 'shown' ? 'hidden' : 'shown'),
    });
    render(<App actions={actions} />);
    fireEvent.click(screen.getByRole('button', { name: 'Debug' }));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  const ready = () => act(() => sim.emit({ kind: 'ready', status: STATUS, clock: RUNNING, catalog: CATALOG }));
  /** A left click: selects what's there. */
  const pick = (at: { x: number; y: number }) =>
    act(() => {
      tools.pointerDown(at);
      tools.pointerUp(at);
    });
  const snapshot = (tick: number, events: PresentationEvent[] = [], squads = [ARMOR], world: TestWorld = {}) =>
    act(() =>
      sim.emit({
        kind: 'snapshot',
        snapshot: testSnapshot(tick, { squads, destroyed: [false], ...world }),
        clock: RUNNING,
        tickMs: 50,
        stepMs: 0.3,
        agents: 2,
        events: events.length > 0 ? [{ tick: tick - 1, events }] : [],
      }),
    );
  const radioLines = () => within(screen.getByTestId('radio')).getAllByRole('listitem');

  it('hands the snapshot listener the events behind each snapshot, and says when a battle is ready', () => {
    ready();
    expect(readies).toBe(1);
    snapshot(1, [{ kind: 'assaultStarted' }, { kind: 'waveArrived', wave: 0 }]);
    snapshot(2);
    expect(heard).toEqual([{ kind: 'assaultStarted' }, { kind: 'waveArrived', wave: 0 }]);
  });

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
    expect(screen.queryByRole('group', { name: 'Speed' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Blow up' })).toBeDisabled();
    expect(battlefield.maps).toEqual([]);
  });

  it('draws the map once the simulation accepted it, and names it in the badge', () => {
    ready();
    expect(battlefield.maps).toEqual([MAP]);
    expect(screen.getByTestId('sim-status')).toHaveTextContent(/^River town · tick 0 · 2 agents/);
    expect(screen.getByTestId('top-bar')).toHaveTextContent('River town');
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
    act(() => sim.emit({ kind: 'snapshot', snapshot: s, clock: { kind: 'running', speed: 2 }, tickMs: 25, stepMs: 0.3, agents: 3000, events: [] }));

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
    snapshot(1);
    expect(screen.getByRole('button', { name: '1×' })).toHaveAttribute('aria-pressed', 'true');

    fireEvent.click(screen.getByRole('button', { name: '4×' }));
    expect(sim.speeds).toEqual([4]);
    // Not pressed until the worker confirms it.
    expect(screen.getByRole('button', { name: '4×' })).toHaveAttribute('aria-pressed', 'false');

    act(() => sim.emit({ kind: 'clock', clock: { kind: 'running', speed: 4 } }));
    expect(screen.getByRole('button', { name: '4×' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('shows the clock paused when the worker says so', () => {
    ready();
    act(() => sim.emit({ kind: 'clock', clock: { kind: 'paused', speed: 1 } }));
    expect(screen.getByTestId('sim-status')).toHaveAttribute('data-clock', 'paused');
    expect(useViewModel.getState().sim).toMatchObject({ kind: 'running', clock: { kind: 'paused', speed: 1 } });
  });

  it('shows rejections and demolitions in the event log', () => {
    ready();
    snapshot(5, [
      {
        kind: 'commandRejected',
        reason: "APC can't go there: ford",
        command: { player: 0, order: { kind: 'debugMoveSquad', squad: ARMOR.ref, to: { x: 1, y: 1 } } },
      },
      { kind: 'demolished', target: 0 },
    ]);
    const log = screen.getByTestId('events');
    expect(log).toHaveTextContent("Rejected: APC can't go there: ford");
    expect(log).toHaveTextContent('Town bridge destroyed');
  });

  it('names a destroyed squad in the log, and keeps shots and deaths out of it', () => {
    ready();
    snapshot(5);
    snapshot(
      6,
      [
        { kind: 'shot', from: { x: 0, y: 0 }, to: { x: 1, y: 1 }, weapon: 0, side: 'defender', hit: true },
        { kind: 'killed', at: { x: 1, y: 1 }, heading: 0, unit: 0, side: 'attacker', by: { kind: 'weapon', weapon: 0 } },
        { kind: 'squadDestroyed', squad: ARMOR.ref, side: 'attacker', unit: 0, at: { x: 1, y: 1 } },
      ],
      [],
    );
    const log = screen.getByTestId('events');
    expect(log).toHaveTextContent('APC destroyed');
    expect(log.querySelectorAll('li')).toHaveLength(1);
    expect(battlefield.events.at(-1)?.tick).toBe(6);
  });

  it("logs its own side's squads breaking, rallying and taking buildings, not the enemy's", () => {
    ready();
    act(() =>
      sim.emit({
        kind: 'snapshot',
        snapshot: testSnapshot(9, { squads: [ARMOR], viewer: Side.Attacker }),
        clock: RUNNING,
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
    expect(Array.from(log.querySelectorAll('li')).map((li) => li.textContent)).toEqual(['APC broke', 'APC rallied']);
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
    snapshot(10, [shot, shot, { kind: 'killed', at: { x: 1, y: 1 }, heading: 0, unit: 0, side: 'defender', by: { kind: 'weapon', weapon: 0 } }]);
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
    pick({ x: 11, y: 4 });
    expect(battlefield.selected).toEqual(RIFLES.ref);
    snapshot(2, [], []);
    expect(battlefield.selected).toBeUndefined();
    expect(screen.queryByTestId('selection')).toBeNull();
  });

  it('selects an own squad and advances it with a right click on open ground', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    pick({ x: 11, y: 4 });
    expect(screen.getByTestId('selection')).toHaveTextContent('Rifle squad · defender · holding · 1/10 · morale 1.00 · suppression 0.00');
    expect(battlefield.selected).toEqual(RIFLES.ref);

    act(() => tools.rightClick({ x: 30, y: 30 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'advance', squad: RIFLES.ref, to: { x: 30, y: 30 } } }]);

    act(() => tools.key('Escape'));
    expect(screen.queryByTestId('selection')).toBeNull();
    expect(battlefield.selected).toBeUndefined();
  });

  it('describes the selected squad in the squad panel: its number, sector and status; Hold halts it where it stands', () => {
    ready();
    const second: TestSquad = { ...RIFLES, ref: { index: 5, version: 1 }, centroid: [3, 2] };
    snapshot(1, [], [RIFLES, second, ARMOR]);
    pick({ x: 3, y: 2 });
    const panel = screen.getByTestId('squad-panel');
    expect(panel).toHaveTextContent('Rifle squad 2');
    expect(panel).toHaveTextContent('Sector A');
    expect(within(panel).getByTestId('squad-status')).toHaveTextContent('Holding');
    // The numbers stay as the squads move and new snapshots come.
    snapshot(2, [], [{ ...second, centroid: [4, 2] }, RIFLES]);
    expect(panel).toHaveTextContent('Rifle squad 2');
    fireEvent.click(within(panel).getByRole('button', { name: /Hold/ }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'advance', squad: second.ref, to: { x: 4, y: 2 } } }]);
  });

  it('arms Assault for the next left click from the squad panel, then goes back to Advance; a right click disarms it', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    pick({ x: 11, y: 4 });
    const panel = screen.getByTestId('squad-panel');
    expect(within(panel).getByRole('button', { name: 'Advance' })).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(within(panel).getByRole('button', { name: 'Assault' }));
    expect(within(panel).getByRole('button', { name: 'Assault' })).toHaveAttribute('aria-pressed', 'true');
    act(() => tools.pointerDown({ x: 30, y: 30 }));
    act(() => tools.pointerUp({ x: 30, y: 30 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'assault', squad: RIFLES.ref, to: { x: 30, y: 30 } } }]);
    expect(within(panel).getByRole('button', { name: 'Advance' })).toHaveAttribute('aria-pressed', 'true');
    // Armed again, a right click disarms it, orders nothing and keeps the squad selected.
    fireEvent.click(within(panel).getByRole('button', { name: 'Assault' }));
    act(() => tools.rightClick({ x: 30, y: 30 }));
    expect(sim.sent).toHaveLength(1);
    expect(within(panel).getByRole('button', { name: 'Advance' })).toHaveAttribute('aria-pressed', 'true');
    expect(battlefield.selected).toEqual(RIFLES.ref);
  });

  it('selects several squads with a window, shows them as a group, and Hold halts each', () => {
    ready();
    const second: TestSquad = { ...RIFLES, ref: { index: 5, version: 1 }, centroid: [3, 2] };
    snapshot(1, [], [RIFLES, second, ARMOR]);
    act(() => {
      tools.pointerDown({ x: 0, y: 0 });
      tools.pointerMove({ x: 20, y: 10 });
      tools.pointerUp({ x: 20, y: 10 });
    });
    expect(battlefield.marks?.squads).toEqual([RIFLES.ref, second.ref]);
    const panel = screen.getByTestId('squad-panel');
    expect(panel).toHaveTextContent('2 squads');
    fireEvent.click(within(panel).getByRole('button', { name: /Hold/ }));
    expect(sim.sent).toEqual([
      { player: 0, order: { kind: 'advance', squad: RIFLES.ref, to: { x: 11, y: 4 } } },
      { player: 0, order: { kind: 'advance', squad: second.ref, to: { x: 3, y: 2 } } },
    ]);
  });

  it('blows up the bridge under a click, and switching tools drops the selection', () => {
    ready();
    snapshot(1, [], [RIFLES]);
    pick({ x: 11, y: 4 });
    fireEvent.click(screen.getByRole('button', { name: 'Blow up' }));
    expect(battlefield.selected).toBeUndefined();

    act(() => tools.pointerDown({ x: 5, y: 1 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'debugDemolish', target: 0 } }]);
  });

  it('shows the build panel in prep: the budget, the palette (dimmed when too dear), keys, and the start button', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep', supplies: { left: 200 }, viewer: Side.Defender });
    const budget = screen.getByTestId('budget');
    expect(budget).toHaveAttribute('data-budget', '200');
    expect(budget).toHaveTextContent('200 of 2,000 left');
    expect(screen.getByRole('button', { name: /Rifle squad/ })).toBeEnabled();
    expect(screen.getByRole('button', { name: /Rifle squad/ })).toHaveTextContent('Rifle squad 101001');
    expect(screen.getByRole('button', { name: /APC/ })).toBeDisabled();
    expect(screen.getByRole('button', { name: /Sandbag position/ })).toHaveTextContent('Sandbag position5/2 m3');
    fireEvent.click(screen.getByRole('button', { name: /Sandbag position/ }));
    expect(screen.getByRole('button', { name: /Sandbag position/ })).toHaveAttribute('aria-pressed', 'true');
    expect(useViewModel.getState().tool).toEqual({ kind: 'build', structure: 0, turned: false, line: undefined });
    expect(screen.getByTestId('notice')).toHaveTextContent('Sandbag position · drag to lay a line');
    fireEvent.click(screen.getByRole('button', { name: /Start the assault/ }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'startAssault' } }]);
    expect(screen.queryByTestId('assault-clock')).toBeNull();

    // The sim says the assault started: the panel goes, the clock counts from the start.
    snapshot(21, [{ kind: 'assaultStarted' }], [], { phase: 'assault', supplies: { left: 200 }, viewer: Side.Defender });
    expect(screen.queryByTestId('prep-panel')).toBeNull();
    snapshot(20 + 20 * 151, [], [], { phase: 'assault', supplies: { left: 200 }, viewer: Side.Defender });
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Assault 02:31');
  });

  it("shows why the player's last order was refused, for four seconds, over the hint", () => {
    vi.useFakeTimers();
    ready();
    const refused = (reason: string): PresentationEvent => ({
      kind: 'commandRejected',
      reason,
      command: { player: 0, order: { kind: 'startAssault' } },
    });
    snapshot(1, [refused('Outside your deployment area'), refused('Not enough budget: needs 100, 30 left')], [], {
      phase: 'prep',
      supplies: { left: 30 },
    });
    expect(screen.getByTestId('notice')).toHaveTextContent('Not enough budget: needs 100, 30 left');
    expect(screen.getByTestId('notice')).toHaveClass('refused');
    act(() => vi.advanceTimersByTime(3900));
    expect(screen.getByTestId('notice')).toHaveTextContent('Not enough budget');
    act(() => vi.advanceTimersByTime(200));
    expect(screen.getByTestId('notice')).not.toHaveTextContent('Not enough budget');
  });

  it('a battle that starts in the assault has no build panel', () => {
    ready();
    snapshot(40);
    expect(screen.queryByTestId('prep-panel')).toBeNull();
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Assault 00:02');
  });

  it('shows the waves in the top bar, and the sectors held and the momentum under the minimap', () => {
    ready();
    const held = { holder: Side.Defender, capture: 0, contested: false, supplied: true, forward: false };
    const lost = { ...held, holder: Side.Attacker };
    snapshot(40, [], [], { sectors: [held], momentum: 0, waves: { arrived: 2, total: 4, nextInTicks: 960 } });
    const bar = screen.getByTestId('top-bar');
    expect(screen.getByTestId('assault-clock')).toHaveTextContent('Assault 00:02');
    expect(bar).toHaveTextContent('Wave 2/4 · next 0:48');
    expect(screen.getByTestId('sectors-held')).toHaveTextContent('1 of 1 held');
    expect(screen.getByTestId('momentum')).toHaveAttribute('data-momentum', '0');
    expect(screen.getByRole('meter', { name: 'Enemy momentum' })).toHaveAttribute('aria-valuenow', '0');
    // A sector falls: the countdown jumps, the meter rises, ▲.
    snapshot(41, [], [], { sectors: [lost], momentum: 0.25, waves: { arrived: 2, total: 4, nextInTicks: 760 } });
    expect(bar).toHaveTextContent('Wave 2/4 · next 0:38');
    expect(screen.getByTestId('sectors-held')).toHaveTextContent('0 of 1 held');
    expect(screen.getByTestId('momentum')).toHaveAttribute('data-momentum', '25');
    expect(screen.getByTestId('momentum')).toHaveTextContent('25% ▲');
    // The last wave in: no countdown.
    snapshot(42, [], [], { sectors: [lost], momentum: 0.25, waves: { arrived: 4, total: 4, nextInTicks: undefined } });
    expect(bar).toHaveTextContent('Wave 4/4');
    expect(bar).not.toHaveTextContent('next');
  });

  it('puts news of the front on the radio with a blue dot, and in the event log', () => {
    ready();
    const sector = (holder: Side) => ({ holder, capture: 0, contested: false, supplied: true, forward: false });
    const world: TestWorld = { viewer: Side.Defender, sectors: [sector(Side.Defender)] };
    snapshot(40, [], [], world);
    snapshot(60, [{ kind: 'sectorTaken', sector: 0, by: 'attacker' }], [], { ...world, sectors: [sector(Side.Attacker)] });
    expect(screen.getByTestId('news')).toHaveTextContent('Sector A lost');
    expect(screen.getByTestId('news').querySelector('.dot-own')).not.toBeNull();
    snapshot(80, [{ kind: 'sectorTaken', sector: 0, by: 'defender' }], [], world);
    snapshot(81, [{ kind: 'waveArrived', wave: 1 }], [], world);
    expect(screen.getAllByTestId('news').map((li) => li.textContent)).toEqual(['00:04Wave 2 arrived', '00:03Sector A retaken', '00:02Sector A lost']);
    expect(screen.getByTestId('events')).toHaveTextContent('Sector A retaken');
  });

  it("puts the enemy commander's reports on the radio, newest first, four at most, the newest hostile one highlighted", () => {
    vi.useFakeTimers();
    ready();
    const at = { x: 10, y: 2 };
    snapshot(40, [{ kind: 'intel', report: { kind: 'massing', sector: 0, at, armor: true } }], [], {
      intel: { kind: 'massing', sector: 0, at, armor: true },
    });
    expect(useViewModel.getState().intel).toEqual({ kind: 'massing', sector: 0, at, armor: true });
    expect(radioLines().map((li) => li.textContent)).toEqual(['00:01Enemy armor massing opposite Sector A']);
    expect(radioLines()[0]).toHaveClass('fresh');
    expect(radioLines()[0]?.querySelector('.dot-enemy')).not.toBeNull();
    act(() => vi.advanceTimersByTime(4100));
    expect(radioLines()[0]).not.toHaveClass('fresh');
    snapshot(1240, [{ kind: 'intel', report: { kind: 'attacking', sector: 0 } }]);
    snapshot(1640, [
      { kind: 'intel', report: { kind: 'reserveCommitted', sector: 0 } },
      { kind: 'intel', report: { kind: 'regrouping', sector: 0 } },
    ]);
    snapshot(1700, [{ kind: 'waveArrived', wave: 1 }]);
    expect(radioLines().map((li) => li.textContent)).toEqual([
      '01:24Wave 2 arrived',
      '01:21"Fall back from Sector A, regroup!"',
      '01:21Enemy reserves moving up to Sector A',
      '01:01Enemy attacking Sector A',
    ]);
    expect(radioLines()[1]).toHaveClass('fresh');
    expect(radioLines()[2]).toHaveClass('older');
    expect(useViewModel.getState().radio).toHaveLength(5);
    // Not in the event log.
    expect(screen.getByTestId('events')).not.toHaveTextContent('Enemy');
  });

  it("puts the enemy's strikes on the radio, not the player's own", () => {
    ready();
    snapshot(40, [
      { kind: 'strikeCalled', side: 'attacker', ability: 0, at: { x: 3, y: 2 } },
      { kind: 'strikeCalled', side: 'defender', ability: 1, at: { x: 3, y: 2 } },
    ]);
    expect(radioLines().map((li) => li.textContent)).toEqual(['00:01Enemy artillery on Sector A']);
  });

  const assault = (tick: number, world: TestWorld = {}) =>
    snapshot(tick, [], [], {
      supplies: { left: 340, earned: 12, spent: 85 },
      abilities: [
        { def: 0, readyInTicks: 0 },
        { def: 1, readyInTicks: 245 },
      ],
      ...world,
    });

  it('shows the Supplies, and the abilities in the bar with their cooldowns', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep' });
    expect(screen.queryByTestId('ability-bar')).toBeNull();
    assault(2);
    const bar = screen.getByTestId('ability-bar');
    expect(bar).toBeVisible();
    expect(screen.getByTestId('supplies')).toHaveAttribute('data-left', '340');
    expect(screen.getByTestId('supplies')).toHaveAttribute('title', 'Earned 12, spent 85');
    const barrage = screen.getByRole('button', { name: /Artillery barrage/ });
    const air = screen.getByRole('button', { name: /Air strike/ });
    expect(barrage).toHaveTextContent('Artillery barrageReady1');
    expect(barrage).not.toHaveClass('blocked');
    expect(air).toHaveClass('cooling');
    expect(air).toHaveTextContent('Ready in 0:13');
  });

  const POST: TestStructure = { ref: { index: 9, version: 1 }, def: 1, side: Side.Defender, area: { x: 0, y: 0, width: 1, height: 1 }, charges: 0, shape: { kind: 'piece' }, built: 1, progress: 0 };

  it('recruits: a click on the command post unfolds the panel, a unit arms the tool, and a click buys a squad', () => {
    ready();
    assault(2, { viewer: Side.Defender, structures: [POST], recruits: [{ unit: 1, readyInTicks: 0, standing: 0 }, { unit: 0, readyInTicks: 45, standing: 0 }] });
    // Folded at first, with the Supplies shown; its head unfolds it, and folds it again.
    const head = screen.getByRole('button', { name: /^Recruit/ });
    expect(screen.getByTestId('supplies')).toHaveAttribute('data-left', '340');
    expect(screen.queryByRole('button', { name: /^Rifle squad/ })).toBeNull();
    fireEvent.click(head);
    expect(screen.getByRole('button', { name: /^Rifle squad/ })).toBeVisible();
    fireEvent.click(head);
    expect(screen.queryByRole('button', { name: /^Rifle squad/ })).toBeNull();
    act(() => tools.pointerDown({ x: 1, y: 1 }));
    act(() => tools.pointerUp({ x: 1, y: 1 }));
    expect(screen.getByRole('button', { name: /^APC/ })).toHaveTextContent('0:03250');
    fireEvent.click(screen.getByRole('button', { name: /^Rifle squad/ }));
    expect(useViewModel.getState().tool).toEqual({ kind: 'recruit', unit: 1 });
    expect(screen.getByTestId('palette-card')).toHaveTextContent('Rifle squad');
    expect(screen.getByTestId('notice')).toHaveTextContent('Rifle squad · click where it goes, or drag a zone');
    act(() => tools.pointerDown({ x: 9, y: 2 }));
    act(() => tools.pointerUp({ x: 9, y: 2 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'recruit', unit: 1, to: { kind: 'point', at: { x: 9, y: 2 } } } }]);
    // It stays armed for the next one; Escape puts it away.
    expect(useViewModel.getState().tool).toEqual({ kind: 'recruit', unit: 1 });
    act(() => tools.key('Escape'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
  });

  it('says why a unit can’t be bought', () => {
    ready();
    const recruits = [{ unit: 1, readyInTicks: 0, standing: 0 }];
    assault(2, { viewer: Side.Defender, recruits });
    fireEvent.click(screen.getByRole('button', { name: /^Recruit/ }));
    expect(screen.getByRole('button', { name: /^Rifle squad/ })).toHaveAttribute('title', 'No command post');
    assault(3, { viewer: Side.Defender, structures: [POST], recruits, supplies: { left: 60 } });
    expect(screen.getByRole('button', { name: /^Rifle squad/ })).toHaveAttribute('title', 'Not enough Supplies: needs 100, 60 left');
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
    act(() => tools.rightClick({ x: 9, y: 2 }));
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
    expect(sim.sent).toHaveLength(1);
    // The bar's button picks it too; there's no ability 3.
    fireEvent.click(screen.getByRole('button', { name: /Air strike/ }));
    expect(useViewModel.getState().tool).toEqual({ kind: 'ability', ability: 1 });
    act(() => tools.key('3'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'ability', ability: 1 });
  });

  it('ignores the ability hotkeys in prep, and a right click puts a palette tool away', () => {
    ready();
    snapshot(1, [], [], { phase: 'prep', supplies: { left: 2000 } });
    act(() => tools.key('1'));
    expect(useViewModel.getState().tool).toEqual({ kind: 'select' });
    fireEvent.click(screen.getByRole('button', { name: /Rifle squad/ }));
    expect(useViewModel.getState().tool).toEqual({ kind: 'deploy', unit: 1 });
    act(() => tools.rightClick({ x: 9, y: 2 }));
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
    expect(screen.getByTestId('error')).toHaveTextContent('map: terrain row 4 has 318 cells');
    expect(screen.getByRole('button', { name: 'Back to title' })).toBeInTheDocument();
    expect(battlefield.maps).toEqual([]);
  });
});
