import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import { useViewModel } from '../state/store';
import { SimStatusBadge } from '../ui/SimStatusBadge';
import { connectSim } from './connectSim';

describe('connectSim', () => {
  let sim: FakeSimClient;

  beforeEach(() => {
    useViewModel.setState({ sim: { kind: 'loading' } });
    sim = new FakeSimClient();
    connectSim(sim, useViewModel.getState().setSim);
    render(<SimStatusBadge />);
  });

  it('shows loading until the simulation reports', () => {
    expect(screen.getByTestId('sim-status')).toHaveTextContent('loading');
  });

  it('shows the tick and state hash once the simulation is ready', () => {
    act(() => sim.send({ kind: 'ready', status: { tick: 100, stateHash: '00ff00ff00ff00ff' } }));

    expect(screen.getByTestId('sim-status')).toHaveTextContent('sim.wasm · tick 100 · 0x00ff00ff00ff00ff');
  });

  it('shows the reason when the simulation fails', () => {
    act(() => sim.send({ kind: 'error', message: 'wasm missing' }));

    const badge = screen.getByTestId('sim-status');
    expect(badge).toHaveTextContent('failed: wasm missing');
    expect(badge).toHaveAttribute('data-state', 'failed');
  });
});
