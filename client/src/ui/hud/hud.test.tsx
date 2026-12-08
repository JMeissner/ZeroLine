// @vitest-environment jsdom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { type MapPicture, type MissionView, useViewModel } from '../../state/store';
import { BuildPanel } from './BuildPanel';
import { HintBar } from './HintBar';
import { Minimap } from './Minimap';
import { PaletteCard } from './PaletteCard';
import { nextPointText } from './TopBar';

const NO_CARD = { role: '', stats: [], strong: [], weak: [] };

const MISSION: MissionView = {
  phase: 'prep',
  budget: 150,
  total: 2000,
  units: [
    {
      index: 0,
      id: 'rifle_squad',
      name: 'Rifle squad',
      cost: 100,
      price: '100',
      soldiers: 10,
      shape: 'squad',
      card: { role: 'Holds ground and houses.', stats: [{ label: 'Range', value: '120 m' }], strong: ['Infantry'], weak: ['Armor', 'MG fire'] },
    },
    { index: 5, id: 'apc', name: 'APC', cost: 250, price: '250', soldiers: 2, shape: 'squad', card: NO_CARD },
  ],
  structures: [{ index: 0, id: 'sandbags', name: 'Sandbag position', cost: 10, price: '5/2 m', soldiers: 0, shape: 'line', card: NO_CARD }],
  assaultSeconds: 0,
  zones: 1,
  momentum: 0,
  waves: { arrived: 0, total: 4, nextSeconds: undefined },
  placed: { squads: 2, squadCost: 200, structures: 1, structureCost: 20 },
  keep: [1],
};

describe('the build panel', () => {
  beforeEach(() => {
    useViewModel.setState({ mission: MISSION, tool: { kind: 'select' }, screen: { kind: 'battle', mission: 'm', mode: 'mission', overlay: 'none' }, missions: [] });
  });

  it('dims what’s too dear, gives each item its key, and sums what’s placed', () => {
    render(<BuildPanel onTool={() => {}} onLoadExample={() => {}} onClear={() => {}} />);
    expect(screen.getByRole('button', { name: /Rifle squad/ })).toBeEnabled();
    expect(screen.getByRole('button', { name: /APC/ })).toBeDisabled();
    expect(screen.getByRole('button', { name: /Sandbag position/ })).toHaveTextContent('3');
    expect(screen.getByTestId('placed')).toHaveTextContent('2 squads placed200');
    expect(screen.getByTestId('placed')).toHaveTextContent('1 structure placed20');
  });

  it('offers Load example defense only when the mission has one', () => {
    const onLoad = vi.fn();
    const { rerender } = render(<BuildPanel onTool={() => {}} onLoadExample={onLoad} onClear={() => {}} />);
    expect(screen.queryByRole('button', { name: 'Load example defense' })).toBeNull();
    useViewModel.setState({ missions: [{ id: 'm', example: true } as never] });
    rerender(<BuildPanel onTool={() => {}} onLoadExample={onLoad} onClear={() => {}} />);
    fireEvent.click(screen.getByRole('button', { name: 'Load example defense' }));
    expect(onLoad).toHaveBeenCalled();
  });
});

describe('the hint bar', () => {
  it('shows the tool’s hint, and a refusal over it', () => {
    useViewModel.setState({ mission: MISSION, tool: { kind: 'deploy', unit: 0 }, notice: undefined, selection: undefined });
    const { rerender } = render(<HintBar />);
    expect(screen.getByTestId('notice')).toHaveTextContent('Rifle squad · drag on the map to draw its zone');
    expect(screen.getByText('Right-click or Esc cancels')).toBeInTheDocument();
    useViewModel.setState({ notice: 'Outside your deployment area' });
    rerender(<HintBar />);
    expect(screen.getByTestId('notice')).toHaveTextContent('Outside your deployment area');
    expect(screen.getByTestId('notice')).toHaveClass('refused');
  });

  it('tells how to place a gun facing a way', () => {
    const gun = { index: 9, id: 'at_gun', name: 'AT gun', cost: 150, price: '150', soldiers: 1, shape: 'gun' as const, card: NO_CARD };
    useViewModel.setState({ mission: { ...MISSION, units: [...MISSION.units, gun] }, tool: { kind: 'deploy', unit: 9 }, notice: undefined, selection: undefined });
    render(<HintBar />);
    expect(screen.getByTestId('notice')).toHaveTextContent('AT gun · press where it stands, drag the way it faces');
  });
});

const PICTURE: MapPicture = { width: 320, height: 200, cellSize: 2, ground: 'data:,', sectors: ['M0 0h1v1h-1z', 'M1 0h1v1h-1z'], borders: [] };

describe('the palette card', () => {
  beforeEach(() => {
    useViewModel.setState({ mission: MISSION, tool: { kind: 'select' } });
  });

  it('shows nothing until a unit is picked, then its words and numbers', () => {
    const { container } = render(<PaletteCard />);
    expect(container).toBeEmptyDOMElement();
    act(() => useViewModel.setState({ tool: { kind: 'deploy', unit: 0 } }));
    const card = screen.getByTestId('palette-card');
    expect(card).toHaveTextContent('Rifle squad');
    expect(card).toHaveTextContent('Holds ground and houses.');
    expect(card).toHaveTextContent('Range120 m');
    expect(card).toHaveTextContent('Effective againstInfantry');
    expect(card).toHaveTextContent('WeaknessesArmorMG fire');
    act(() => useViewModel.setState({ tool: { kind: 'select' } }));
    expect(screen.queryByTestId('palette-card')).toBeNull();
  });
});

describe('the minimap', () => {
  beforeEach(() => {
    useViewModel.setState({
      picture: PICTURE,
      mission: MISSION,
      sectors: [
        { name: 'A', holder: 'defender', contested: false },
        { name: 'B', holder: 'attacker', contested: false },
      ],
      camera: { x: 100, y: 40, width: 200, height: 100 },
      view: { kind: 'side', side: 'defender' },
    });
  });

  it('draws the camera’s view and washes the enemy’s sectors', () => {
    render(<Minimap onLook={() => {}} />);
    const view = screen.getByTestId('minimap-view');
    expect(view).toHaveAttribute('x', '50');
    expect(view).toHaveAttribute('width', '100');
    expect(document.querySelectorAll('.wash-enemy')).toHaveLength(1);
    act(() => useViewModel.setState({ camera: { x: 300, y: 40, width: 200, height: 100 } }));
    expect(screen.getByTestId('minimap-view')).toHaveAttribute('x', '150');
  });

  it('moves the camera to a click, in meters', () => {
    const onLook = vi.fn();
    render(<Minimap onLook={onLook} />);
    const svg = screen.getByRole('img', { name: 'Minimap' });
    svg.getBoundingClientRect = () => ({ left: 10, top: 20, width: 256, height: 160, right: 266, bottom: 180, x: 10, y: 20, toJSON: () => ({}) });
    fireEvent.pointerDown(svg, { button: 0, clientX: 10 + 64, clientY: 20 + 120, pointerId: 1 });
    // A quarter across and three quarters down a 640 × 400 m map.
    expect(onLook).toHaveBeenCalledWith({ x: 160, y: 300 });
  });
});

describe('the top bar', () => {
  it('counts down to the next command point, and says nothing at the maximum', () => {
    expect(nextPointText({ points: 6, max: 10, progress: 0.4, every: 15 })).toBe('+1 in 0:09');
    expect(nextPointText({ points: 10, max: 10, progress: 0, every: 15 })).toBeUndefined();
    expect(nextPointText({ points: 2, max: 10, progress: 0.4, every: 0 })).toBeUndefined();
  });
});
