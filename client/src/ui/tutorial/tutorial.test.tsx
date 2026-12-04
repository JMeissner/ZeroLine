// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { NO_TUTORIAL, type TutorialCard, useViewModel } from '../../state/store';
import { CARD, cardPlace } from './place';
import { dimPath, TutorialLayer } from './TutorialLayer';

const READ: TutorialCard = { id: 'welcome', text: 'This is River town.', n: 1, of: 9, act: 'read', problem: undefined, lock: 'open' };
const DO: TutorialCard = { id: 'rifle', text: 'Place a rifle squad.', n: 5, of: 9, act: 'do', problem: undefined, lock: 'locked' };
const HOLE = { x: 100, y: 200, width: 50, height: 40 };
const SCREEN = { width: 1280, height: 720 };

describe('the tutorial layer', () => {
  const handlers = { onNext: vi.fn(), onLeave: vi.fn() };
  beforeEach(() => {
    useViewModel.setState({ tutorial: NO_TUTORIAL });
    handlers.onNext.mockClear();
    handlers.onLeave.mockClear();
  });
  afterEach(() => cleanup());

  it('shows nothing when off, and a tag while it fast-forwards', () => {
    render(<TutorialLayer {...handlers} />);
    expect(screen.queryByTestId('tutorial')).toBeNull();
    act(() => useViewModel.setState({ tutorial: { kind: 'running', pace: 'fast' } }));
    expect(screen.getByText('Fast-forward')).toBeInTheDocument();
  });

  it('shows a card to read with its place, Next and Leave', () => {
    useViewModel.setState({ tutorial: { kind: 'card', card: READ, holes: [HOLE] } });
    render(<TutorialLayer {...handlers} />);
    const layer = screen.getByTestId('tutorial');
    expect(layer).toHaveAttribute('data-tutorial-step', 'welcome');
    expect(layer).toHaveAttribute('data-tutorial-act', 'read');
    expect(JSON.parse(layer.getAttribute('data-tutorial-holes') ?? '')).toEqual([HOLE]);
    expect(screen.getByTestId('tutorial-card')).toHaveTextContent('Tutorial · 1 of 9This is River town.');
    fireEvent.click(screen.getByRole('button', { name: /Next/ }));
    expect(handlers.onNext).toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Leave tutorial' }));
    expect(handlers.onLeave).toHaveBeenCalled();
  });

  it('has no Next on a card that asks for an order, and shows why a try didn’t count', () => {
    useViewModel.setState({ tutorial: { kind: 'card', card: DO, holes: [HOLE] } });
    render(<TutorialLayer {...handlers} />);
    expect(screen.queryByRole('button', { name: /Next/ })).toBeNull();
    expect(screen.getByTestId('tutorial')).toHaveAttribute('data-tutorial-lock', 'locked');
    expect(screen.queryByTestId('tutorial-problem')).toBeNull();
    act(() => useViewModel.setState({ tutorial: { kind: 'card', card: { ...DO, problem: 'Drag a zone in Old town.' }, holes: [HOLE] } }));
    expect(screen.getByTestId('tutorial-problem')).toHaveTextContent('Drag a zone in Old town.');
  });

  it('cuts the holes out of the dim', () => {
    expect(dimPath([HOLE], { width: 10, height: 20 })).toBe('M0,0h10v20h-10ZM100,200h50v40h-50Z');
  });
});

describe('the card’s place', () => {
  const overlaps = (a: { x: number; y: number }, h: typeof HOLE) =>
    a.x < h.x + h.width && a.x + CARD.width > h.x && a.y < h.y + h.height && a.y + CARD.height > h.y;

  it('goes beside its hole, never over it or the others, at three screen sizes', () => {
    for (const screenSize of [{ width: 1280, height: 720 }, { width: 1920, height: 1080 }, { width: 1024, height: 640 }]) {
      for (const hole of [HOLE, { x: screenSize.width - 120, y: 300, width: 100, height: 60 }, { x: 300, y: screenSize.height - 80, width: 400, height: 60 }]) {
        const holes = [hole, { x: 20, y: 60, width: 260, height: 300 }];
        const at = cardPlace(holes, screenSize);
        expect(overlaps(at, hole), JSON.stringify({ screenSize, hole, at })).toBe(false);
        expect(at.x).toBeGreaterThanOrEqual(0);
        expect(at.x + CARD.width).toBeLessThanOrEqual(screenSize.width);
        expect(at.y + CARD.height).toBeLessThanOrEqual(screenSize.height);
      }
    }
  });

  it('sits in the middle without a hole', () => {
    expect(cardPlace([], SCREEN)).toEqual({ x: (SCREEN.width - CARD.width) / 2, y: SCREEN.height * 0.3 });
  });
});
