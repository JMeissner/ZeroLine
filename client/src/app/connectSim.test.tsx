import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Snapshot } from '../bridge/snapshot';
import { Side } from '../bridge/snapshot';
import { testSnapshot } from '../bridge/testSnapshots';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { connectSim, type SnapshotSink } from './connectSim';

const STATUS = { tick: 0, agentCount: 2, stateHash: '00ff00ff00ff00ff' };

class FakeBattlefield implements SnapshotSink {
  readonly received: { snapshot: Snapshot; tickMs: number }[] = [];
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.received.push({ snapshot, tickMs });
  }
}

describe('the client wiring', () => {
  let sim: FakeSimClient;
  let battlefield: FakeBattlefield;

  beforeEach(() => {
    useViewModel.setState({ sim: { kind: 'loading' }, fps: 0 });
    sim = new FakeSimClient();
    battlefield = new FakeBattlefield();
    connectSim(sim, useViewModel.getState().setSim, battlefield);
    render(<App onSpeed={(speed) => sim.setSpeed(speed)} />);
  });

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
    expect(screen.getByRole('button', { name: '1x' })).toBeDisabled();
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

  it('shows the reason when the simulation fails', () => {
    act(() => sim.send({ kind: 'error', message: 'wasm missing' }));

    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('failed: wasm missing');
    expect(badge).toHaveAttribute('data-state', 'failed');
  });
});
