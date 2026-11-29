import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { MapDef } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { Side } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { testSnapshot } from '../bridge/testSnapshots';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { type Battlefield, connectSim } from './connectSim';

const STATUS = { tick: 0, agentCount: 2, stateHash: '00ff00ff00ff00ff' };
const MAP: MapDef = { ...testMap(['..~..']), name: 'River town' };

class FakeBattlefield implements Battlefield {
  readonly maps: MapDef[] = [];
  readonly received: { snapshot: Snapshot; tickMs: number }[] = [];
  showMap(map: MapDef): void {
    this.maps.push(map);
  }
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.received.push({ snapshot, tickMs });
  }
}

describe('the client wiring', () => {
  let sim: FakeSimClient;
  let battlefield: FakeBattlefield;

  beforeEach(() => {
    useViewModel.setState({ sim: { kind: 'loading' }, fps: 0, zoom: 1 });
    sim = new FakeSimClient();
    battlefield = new FakeBattlefield();
    connectSim(sim, MAP, useViewModel.getState().setSim, battlefield);
    render(<App onSpeed={(speed) => sim.setSpeed(speed)} />);
  });

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
    expect(screen.getByRole('button', { name: '1x' })).toBeDisabled();
    expect(battlefield.maps).toEqual([]);
  });

  it('draws the map once the simulation accepted it, and names it in the badge', () => {
    act(() => sim.send({ kind: 'ready', status: STATUS, speed: 1 }));
    expect(battlefield.maps).toEqual([MAP]);
    expect(screen.getByTestId('sim-status')).toHaveTextContent(/^River town · tick 0 · 2 agents/);
  });

  it('shows the zoom', () => {
    act(() => sim.send({ kind: 'ready', status: STATUS, speed: 1 }));
    act(() => useViewModel.getState().setZoom(2.345));
    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('zoom 2.3x');
    expect(badge).toHaveAttribute('data-zoom', '2.35');
  });

  it('sends snapshots to the battlefield and shows tick and agent count', () => {
    act(() => sim.send({ kind: 'ready', status: STATUS, speed: 1 }));
    const snapshot = testSnapshot(120, [
      { prev: [0, 0], pos: [1, 1], side: Side.Defender },
      { prev: [2, 2], pos: [3, 3], side: Side.Attacker },
    ]);
    act(() => sim.send({ kind: 'snapshot', snapshot, speed: 2, tickMs: 25, stepMs: 0.3 }));

    expect(battlefield.received).toEqual([{ snapshot, tickMs: 25 }]);
    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('tick 120 · 2 agents');
    expect(badge).toHaveTextContent('step 0.30 ms');
    expect(badge).toHaveAttribute('data-tick', '120');
  });

  it('shows the speed the worker reports, and asks for a new one on click', () => {
    act(() => sim.send({ kind: 'ready', status: STATUS, speed: 1 }));
    expect(screen.getByRole('button', { name: '1x' })).toHaveAttribute('aria-pressed', 'true');

    fireEvent.click(screen.getByRole('button', { name: '4x' }));
    expect(sim.speeds).toEqual([4]);
    // Not pressed until the worker confirms it.
    expect(screen.getByRole('button', { name: '4x' })).toHaveAttribute('aria-pressed', 'false');

    const snapshot = testSnapshot(1, []);
    act(() => sim.send({ kind: 'snapshot', snapshot, speed: 4, tickMs: 12.5, stepMs: 0 }));
    expect(screen.getByRole('button', { name: '4x' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('shows the reason when the simulation fails, and draws no map', () => {
    act(() => sim.send({ kind: 'error', message: 'map: terrain row 4 has 318 cells, expected 320' }));

    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('failed: map: terrain row 4 has 318 cells, expected 320');
    expect(badge).toHaveAttribute('data-state', 'failed');
    expect(battlefield.maps).toEqual([]);
  });
});
