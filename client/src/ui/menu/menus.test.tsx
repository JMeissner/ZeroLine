// @vitest-environment jsdom
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_SETTINGS, type MissionCard, NO_TITLE, useViewModel } from '../../state/store';
import { MissionsScreen, medalsText } from './MissionsScreen';
import { PauseMenu } from './PauseMenu';
import { SettingsPanel } from './SettingsPanel';
import { TitleScreen } from './TitleScreen';

const CARD: MissionCard = {
  id: 'river-town',
  n: 1,
  name: 'Hold the line',
  map: 'River town',
  objective: 'Hold West road and Church hill for 10:00',
  question: 'Where do you hold the river?',
  brief: 'Hold.',
  length: '10–20 minutes',
  enemy: 'Steamroller',
  budget: 2000,
  abilities: ['Artillery barrage'],
  area: '640 × 400 m',
  picture: undefined,
  territory: ['defender', 'attacker'],
  keep: [0],
  example: false,
};
const BRIDGES: MissionCard = { ...CARD, id: 'river-town-bridges', n: 2, name: 'Delay and demolish' };

describe('the title', () => {
  const handlers = { onContinue: vi.fn(), onTutorial: vi.fn(), onMissions: vi.fn(), onSettings: vi.fn(), onQuit: vi.fn() };
  beforeEach(() => {
    useViewModel.setState({
      title: { ...NO_TITLE, tagline: 'Build a defense.' },
      suspended: undefined,
      missions: [CARD],
      best: {},
      mission: undefined,
      tutorialNext: undefined,
      tutorialProgress: 'new',
    });
  });

  it('puts the Tutorial first, marked Start here, until it was finished; T is its key', () => {
    useViewModel.setState({ tutorialNext: { mission: 'river-town', name: 'Hold the line' } });
    const { unmount } = render(<TitleScreen {...handlers} />);
    const [first, second] = within(screen.getByRole('navigation', { name: 'Main menu' })).getAllByRole('button');
    expect(first).toHaveTextContent('TutorialTStart here');
    expect(first).toHaveClass('primary');
    expect(second).not.toHaveClass('primary');
    fireEvent.click(first as HTMLElement);
    expect(handlers.onTutorial).toHaveBeenCalled();
    unmount();
    useViewModel.setState({ tutorialProgress: 'done' });
    render(<TitleScreen {...handlers} />);
    const items = within(screen.getByRole('navigation', { name: 'Main menu' })).getAllByRole('button');
    expect(items.map((b) => b.querySelector('.menu-label')?.textContent)).toEqual(['Missions', 'Tutorial', 'Settings']);
    expect(items[0]).toHaveClass('primary');
  });

  it('shows Continue only with a suspended battle', () => {
    render(<TitleScreen {...handlers} />);
    expect(screen.queryByRole('button', { name: /Continue/ })).toBeNull();
    expect(screen.getByRole('button', { name: /Missions/ })).toHaveClass('primary');
    act(() => useViewModel.setState({ suspended: 'river-town', best: { 'river-town': 'silver' } }));
    fireEvent.click(screen.getByRole('button', { name: /Continue/ }));
    expect(handlers.onContinue).toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /Continue/ })).toHaveTextContent('River town · Hold the line · best medal Silver');
  });

  it('has Quit only on the desktop', () => {
    const { rerender } = render(<TitleScreen {...handlers} />);
    expect(screen.queryByRole('button', { name: /Quit/ })).toBeNull();
    useViewModel.setState({ title: { ...NO_TITLE, platform: 'desktop' } });
    rerender(<TitleScreen {...handlers} />);
    fireEvent.click(screen.getByRole('button', { name: /Quit/ }));
    expect(handlers.onQuit).toHaveBeenCalled();
  });
});

describe('the missions', () => {
  beforeEach(() => {
    useViewModel.setState({ missions: [CARD, BRIDGES], best: { 'river-town': 'silver' }, highlight: undefined, picture: undefined });
  });

  it('show each card’s medals and best, and count the medals', () => {
    const onPlay = vi.fn();
    render(<MissionsScreen onBack={() => {}} onPlay={onPlay} onHighlight={() => {}} />);
    const [town, bridges] = screen.getAllByTestId('mission-card');
    expect(town).toHaveTextContent('Best: Silver');
    expect(within(town as HTMLElement).getAllByRole('img', { name: /Bronze|Silver/ }).map((m) => m.getAttribute('data-state'))).toEqual(['earned', 'earned']);
    expect(bridges).toHaveTextContent('Not played');
    expect(screen.getByText('2 of 10 medals')).toBeInTheDocument();
    fireEvent.click(within(bridges as HTMLElement).getByRole('button', { name: 'Play Delay and demolish' }));
    expect(onPlay).toHaveBeenCalledWith('river-town-bridges');
  });

  it('highlight the last played card (the first without one)', () => {
    const { rerender } = render(<MissionsScreen onBack={() => {}} onPlay={() => {}} onHighlight={() => {}} />);
    expect(screen.getAllByTestId('mission-card')[0]).toHaveClass('highlighted');
    useViewModel.setState({ highlight: 'river-town-bridges' });
    rerender(<MissionsScreen onBack={() => {}} onPlay={() => {}} onHighlight={() => {}} />);
    expect(screen.getAllByTestId('mission-card')[1]).toHaveClass('highlighted');
    expect(medalsText([CARD], { 'river-town': 'diamond' })).toBe('5 of 5 medals');
  });

  it('highlight a row on a click, and Start mission plays the highlighted one', () => {
    const onPlay = vi.fn();
    const onHighlight = vi.fn();
    useViewModel.setState({ highlight: 'river-town-bridges' });
    render(<MissionsScreen onBack={() => {}} onPlay={onPlay} onHighlight={onHighlight} />);
    fireEvent.click(within(screen.getAllByTestId('mission-card')[0] as HTMLElement).getByRole('button', { name: /^Hold the line/ }));
    expect(onHighlight).toHaveBeenCalledWith('river-town');
    expect(screen.getByRole('main', { name: 'Delay and demolish' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /^Start mission/ }));
    expect(onPlay).toHaveBeenCalledWith('river-town-bridges');
  });
});

describe('the settings', () => {
  it('write every change through', () => {
    useViewModel.setState({ settings: DEFAULT_SETTINGS });
    const onChange = vi.fn();
    render(<SettingsPanel onChange={onChange} onBack={() => {}} />);
    fireEvent.click(within(screen.getByRole('group', { name: 'Key hints' })).getByRole('button', { name: 'Hide' }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, keyHints: 'hide' });
    fireEvent.click(within(screen.getByRole('group', { name: 'Frame meter' })).getByRole('button', { name: 'Show' }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, frameMeter: 'show' });
    fireEvent.click(screen.getByRole('button', { name: 'Low' }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, quality: 'low' });
    fireEvent.change(screen.getByRole('slider', { name: 'Master' }), { target: { value: '35' } });
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, volume: 35 });
    fireEvent.change(screen.getByRole('slider', { name: 'Effects' }), { target: { value: '50' } });
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, effects: 50 });
    fireEvent.change(screen.getByRole('slider', { name: 'Music' }), { target: { value: '0' } });
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, music: 0 });
    fireEvent.click(within(screen.getByRole('group', { name: 'Sound' })).getByRole('button', { name: 'Off' }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, sound: 'off' });
    expect(screen.queryByText('Sound comes in a later build.')).not.toBeInTheDocument();
  });
});

describe('the pause menu', () => {
  it('calls its handlers', () => {
    const h = { onResume: vi.fn(), onRestart: vi.fn(), onSettings: vi.fn(), onQuitToMissions: vi.fn(), onQuitToTitle: vi.fn() };
    render(<PauseMenu {...h} />);
    fireEvent.click(screen.getByRole('button', { name: /Resume/ }));
    fireEvent.click(screen.getByRole('button', { name: /Restart/ }));
    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    fireEvent.click(screen.getByRole('button', { name: 'Quit to missions' }));
    fireEvent.click(screen.getByRole('button', { name: 'Quit to title' }));
    for (const fn of Object.values(h)) expect(fn).toHaveBeenCalledTimes(1);
  });
});
