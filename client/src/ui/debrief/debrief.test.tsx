// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { type DebriefView, useViewModel } from '../../state/store';
import { DebriefScreen } from './DebriefScreen';
import { momentumPath } from './MomentumChart';

const LOST: DebriefView = {
  outcome: 'lost',
  mission: 'River town · Hold the line',
  title: 'Old town fell at 11:20',
  story: ['It started at Old town.', 'Then Church hill at 11:20.'],
  enemy: ['It opened with recon in force.', 'At 2:33 it switched to a siege because its guns were ready.'],
  held: 680,
  seconds: 900,
  heldNote: '3:40 short',
  card: undefined,
  total: undefined,
  tier: undefined,
  breaks: [{ n: 1, sector: 'Old town', at: '5:40', why: ['2 squads broke', 'Massing reported at 2:10'] }],
  momentum: [0, 0.1, 0.5],
  breakSeconds: [340],
  timeline: [
    { at: 0, time: '0:00', label: 'Assault', kind: 'start' },
    { at: 680, time: '11:20', label: 'Lost', kind: 'end' },
  ],
  stats: [{ label: 'Squads lost', value: '3 / 9' }],
};

describe('the debrief page', () => {
  const handlers = { onTryAgain: vi.fn(), onChangeDefense: vi.fn(), onMissions: vi.fn(), onPlayNext: vi.fn(), onFrame: vi.fn() };
  beforeEach(() => {
    useViewModel.setState({ debrief: LOST, screen: { kind: 'debrief', mission: 'river-town', mode: 'mission' }, best: { 'river-town': 'silver' } });
  });

  it('shows a loss: the title, time held, what broke, and no medal', () => {
    render(<DebriefScreen {...handlers} />);
    expect(screen.getByTestId('debrief')).toHaveAttribute('data-outcome', 'lost');
    expect(screen.getByTestId('debrief-title')).toHaveTextContent('Old town fell at 11:20');
    expect(screen.getByText('Defeat')).toBeInTheDocument();
    expect(screen.getByRole('meter', { name: 'Time held' })).toHaveAttribute('aria-valuenow', '76');
    expect(screen.getByText('3:40 short')).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'What broke' })).toHaveTextContent('Old town5:402 squads broke · Massing reported at 2:10');
    expect(screen.getByTestId('medal')).toHaveTextContent('No medal this time');
    expect(screen.getByText('Best: Silver')).toBeInTheDocument();
    expect(screen.queryByTestId('score-card')).toBeNull();
    // The frame reports where the field goes.
    expect(handlers.onFrame).toHaveBeenCalled();
  });

  it('shows a win: the score card and the medal', () => {
    useViewModel.setState({
      debrief: { ...LOST, outcome: 'won', title: 'Held until 15:00', card: [{ label: '3 sectors held', points: 1200 }], total: 1200, tier: 'gold', breaks: [] },
    });
    render(<DebriefScreen {...handlers} />);
    expect(screen.getByText('Victory')).toBeInTheDocument();
    expect(screen.getByTestId('score-card')).toHaveTextContent('3 sectors held1,200');
    expect(screen.getByTestId('medal')).toHaveTextContent('Gold');
    expect(screen.queryByRole('region', { name: 'What broke' })).toBeNull();
  });

  it('offers Try again and Change the defense after a mission, and the next mission after the tutorial', () => {
    const { unmount } = render(<DebriefScreen {...handlers} />);
    expect(screen.getByRole('button', { name: /Try again/ })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Play/ })).toBeNull();
    unmount();
    useViewModel.setState({
      screen: { kind: 'debrief', mission: 'river-town-tutorial', mode: 'tutorial' },
      tutorialNext: { mission: 'river-town', name: 'Hold the line' },
    });
    render(<DebriefScreen {...handlers} />);
    expect(screen.queryByRole('button', { name: /Try again/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /Change the defense/ })).toBeNull();
    const next = screen.getByRole('button', { name: /Play Hold the line/ });
    expect(next).toHaveAttribute('data-tutorial', 'next');
    fireEvent.click(next);
    expect(handlers.onPlayNext).toHaveBeenCalled();
  });

  it('draws the momentum as a line over the assault', () => {
    expect(momentumPath([0, 1], 1)).toBe('M0.0,80.0 L560.0,6.0');
    expect(momentumPath([], 10)).toBe('');
  });
});
