import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Catalog, MapDef, PresentationEvent, SquadRef } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { Side } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { type TestSquad, testSnapshot } from '../bridge/testSnapshots';
import { NO_SQUADS, useViewModel } from '../state/store';
import { App } from '../ui/App';
import { type Battlefield, connectSim } from './connectSim';
import { ToolHost } from './ToolHost';

const STATUS = { tick: 0, agentCount: 2, stateHash: '00ff00ff00ff00ff' };
const MAP: MapDef = {
  ...testMap(['..~~~..', '..~~~..']),
  name: 'River town',
  destructibles: [{ kind: 'bridge', name: 'Town bridge', area: { x: 1, y: 0, width: 5, height: 1 }, hp: 100 }],
};
const CATALOG: Catalog = {
  units: [{ id: 'light_armor', name: 'Light armor', squadSize: 2, radius: 1.5, movement: 1 }],
  movementClasses: [
    { id: 'foot', name: 'On foot' },
    { id: 'vehicle', name: 'Vehicle' },
  ],
};
const ARMOR: TestSquad = { ref: { index: 1, version: 1 }, side: Side.Attacker, unit: 0, status: 'moving', centroid: [12, 3], target: [2, 3] };

class FakeBattlefield implements Battlefield {
  readonly maps: MapDef[] = [];
  readonly received: { snapshot: Snapshot; tickMs: number }[] = [];
  selected: SquadRef | undefined;
  showMap(map: MapDef): void {
    this.maps.push(map);
  }
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.received.push({ snapshot, tickMs });
  }
  setSelection(selected: SquadRef | undefined): void {
    this.selected = selected;
  }
}

describe('the client wiring', () => {
  let sim: FakeSimClient;
  let battlefield: FakeBattlefield;
  let tools: ToolHost;

  beforeEach(() => {
    useViewModel.setState({ sim: { kind: 'loading' }, fps: 0, zoom: 1, tool: { kind: 'idle' }, selection: undefined, squads: NO_SQUADS, events: [] });
    sim = new FakeSimClient();
    battlefield = new FakeBattlefield();
    const view = useViewModel.getState();
    tools = new ToolHost(sim, MAP, view, battlefield);
    connectSim(sim, MAP, view, battlefield, (snapshot, catalog) => tools.update(snapshot, catalog));
    render(<App onSpeed={(speed) => sim.setSpeed(speed)} onTool={(tool) => tools.choose(tool)} />);
  });

  const ready = () => act(() => sim.emit({ kind: 'ready', status: STATUS, speed: 1, catalog: CATALOG }));
  const snapshot = (tick: number, events: PresentationEvent[] = []) =>
    act(() => sim.emit({ kind: 'snapshot', snapshot: testSnapshot(tick, { squads: [ARMOR], destroyed: [false] }), speed: 1, tickMs: 50, stepMs: 0.3, events }));

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
    expect(screen.getByRole('button', { name: '1x' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Move' })).toBeDisabled();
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
    act(() => sim.emit({ kind: 'snapshot', snapshot: s, speed: 2, tickMs: 25, stepMs: 0.3, events: [] }));

    expect(battlefield.received).toEqual([{ snapshot: s, tickMs: 25 }]);
    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('tick 120 · 2 agents');
    expect(badge).toHaveTextContent('step 0.30 ms');
    expect(badge).toHaveAttribute('data-tick', '120');

    snapshot(121);
    expect(screen.getByTestId('squad-counts')).toHaveTextContent('squads: 1 · moving 1 · arrived 0 · no route 0');
  });

  it('shows the speed the worker reports, and asks for a new one on click', () => {
    ready();
    expect(screen.getByRole('button', { name: '1x' })).toHaveAttribute('aria-pressed', 'true');

    fireEvent.click(screen.getByRole('button', { name: '4x' }));
    expect(sim.speeds).toEqual([4]);
    // Not pressed until the worker confirms it.
    expect(screen.getByRole('button', { name: '4x' })).toHaveAttribute('aria-pressed', 'false');

    act(() => sim.emit({ kind: 'snapshot', snapshot: testSnapshot(1), speed: 4, tickMs: 12.5, stepMs: 0, events: [] }));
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

  it('selects a squad with the move tool and sends its order', () => {
    ready();
    snapshot(1);
    fireEvent.click(screen.getByRole('button', { name: 'Move' }));
    expect(screen.getByRole('button', { name: 'Move' })).toHaveAttribute('aria-pressed', 'true');

    act(() => tools.pointerDown({ x: 11, y: 4 }));
    expect(screen.getByTestId('selection')).toHaveTextContent('Light armor · attacker · moving');
    expect(battlefield.selected).toEqual(ARMOR.ref);

    act(() => tools.pointerDown({ x: 30, y: 30 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'debugMoveSquad', squad: ARMOR.ref, to: { x: 30, y: 30 } } }]);

    act(() => tools.key('Escape'));
    expect(screen.getByTestId('selection')).toHaveTextContent('click a squad');
    expect(battlefield.selected).toBeUndefined();
  });

  it('blows up the bridge under a click, and switching tools drops the selection', () => {
    ready();
    snapshot(1);
    fireEvent.click(screen.getByRole('button', { name: 'Move' }));
    act(() => tools.pointerDown({ x: 11, y: 4 }));
    fireEvent.click(screen.getByRole('button', { name: 'Blow up' }));
    expect(battlefield.selected).toBeUndefined();

    act(() => tools.pointerDown({ x: 5, y: 1 }));
    expect(sim.sent).toEqual([{ player: 0, order: { kind: 'debugDemolish', target: 0 } }]);
  });

  it('shows the reason when the simulation fails, and draws no map', () => {
    act(() => sim.emit({ kind: 'error', message: 'map: terrain row 4 has 318 cells, expected 320' }));

    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('failed: map: terrain row 4 has 318 cells, expected 320');
    expect(badge).toHaveAttribute('data-state', 'failed');
    expect(battlefield.maps).toEqual([]);
  });
});
