// @vitest-environment jsdom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../bridge/FakeSimClient';
import type { Catalog, MapDef, MissionResult, PresentationEvent } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { testMap } from '../bridge/testMaps';
import { testSnapshot, type TestWorld } from '../bridge/testSnapshots';
import { useViewModel } from '../state/store';
import { BridgeButtons } from '../ui/hud/BridgeButtons';
import { ObjectivePanel } from '../ui/hud/ObjectivePanel';
import { type Battlefield, connectSim } from './connectSim';

const MAP: MapDef = {
  ...testMap(['..~~~..', '..~~~..']),
  name: 'River town',
  destructibles: [{ kind: 'bridge', name: 'Town bridge', area: { x: 1, y: 0, width: 5, height: 1 }, hp: 100 }],
};

const CATALOG = {
  units: [],
  weapons: [],
  movementClasses: [],
  structures: [],
  abilities: [],
  sightGrid: { width: 4, height: 1, cellSize: 4 },
  mission: {
    player: 'defender',
    budget: 100,
    deploy: [0],
    units: [],
    structures: [],
    limits: [],
    waves: 1,
    waveInterval: 60,
    abilities: {
      defender: { use: [], commandPoints: { start: 0, every: 0, max: 0 } },
      attacker: { use: [], commandPoints: { start: 0, every: 0, max: 0 } },
    },
    briefing: { name: 'Wire', text: 'Blow it.' },
    objective: {
      kind: 'demolish',
      seconds: 300,
      keep: [0],
      bridges: [0],
      score: {
        per: { held: 400, retaken: 200, kept: 10, budget: 1, secondsLeft: 5 },
        tiers: { silver: 1, gold: 2, platinum: 3, diamond: 4 },
      },
    },
  },
} as unknown as Catalog;

const NOWHERE: Battlefield = { showMap: () => {}, setSnapshot: () => {}, addEvents: () => {} };

describe('the objective in the battle', () => {
  let sim: FakeSimClient;
  let blown: number[];
  let looked: { x: number; y: number }[];
  let resolved: MissionResult[];

  beforeEach(() => {
    useViewModel.setState({ objective: undefined, debrief: undefined, briefing: undefined, radio: [], mission: undefined, camera: { x: 0, y: 0, width: 100, height: 100 } });
    sim = new FakeSimClient();
    blown = [];
    looked = [];
    resolved = [];
    connectSim(sim, MAP, useViewModel.getState(), NOWHERE, undefined, { onResolved: (r) => resolved.push(r) });
    render(
      <>
        <ObjectivePanel onLook={(at) => looked.push(at)} />
        <BridgeButtons onBlow={(b) => blown.push(b)} />
      </>,
    );
  });

  const ready = () => act(() => sim.emit({ kind: 'ready', status: { tick: 0, agentCount: 0, stateHash: '0' }, clock: { kind: 'running', speed: 1 }, catalog: CATALOG }));
  const snapshot = (tick: number, world: TestWorld, events: PresentationEvent[] = []) =>
    act(() =>
      sim.emit({
        kind: 'snapshot',
        snapshot: testSnapshot(tick, { viewer: Side.Defender, ...world }),
        clock: { kind: 'running', speed: 1 },
        tickMs: 50,
        stepMs: 0,
        agents: 0,
        events: events.length > 0 ? [{ tick: tick - 1, events }] : [],
      }),
    );
  const bridge = (wiring: number, destroyed = false) => ({ destructibles: [{ destroyed, holder: undefined, seated: 0, wiring }] });

  it('briefs on ready, shows the clock and the wiring, and a Blow button at the bridge once wired', () => {
    ready();
    expect(useViewModel.getState().briefing?.objective).toBe('Blow Town bridge by 5:00. Keep Sector A.');
    snapshot(1, { ...bridge(0.45), ticksLeft: 20 * 252 });
    expect(screen.getByTestId('objective-panel')).toHaveTextContent('WireBlow Town bridge');
    expect(useViewModel.getState().objective?.secondsLeft).toBe(252);
    expect(screen.getByTestId('charge')).toHaveTextContent('wiring 45%');
    expect(screen.queryByRole('button', { name: 'Blow Town bridge' })).toBeNull();
    fireEvent.click(screen.getByTestId('charge'));
    expect(looked).toEqual([{ x: (1 + 5 / 2) * MAP.cellSize, y: (1 / 2) * MAP.cellSize }]);
    snapshot(2, { ...bridge(1), ticksLeft: 20 * 250 }, [{ kind: 'wired', bridge: 0, side: 'defender' }]);
    expect(screen.getByTestId('charge')).toHaveAttribute('data-state', 'wired');
    expect(useViewModel.getState().radio[0]?.text).toBe('Town bridge wired');
    const blow = screen.getByRole('button', { name: 'Blow Town bridge' });
    // Over the bridge's middle on a 1024 × 768 window seeing 100 × 100 m.
    expect(blow.style.left).toBe(`${((3.5 * MAP.cellSize) / 100) * window.innerWidth}px`);
    fireEvent.click(blow);
    expect(blown).toEqual([0]);
    snapshot(3, { ...bridge(0, true), ticksLeft: 20 * 249 });
    expect(screen.getByTestId('charge')).toHaveTextContent('down');
  });

  it('writes the debrief when the battle is decided, and a restart starts the panel fresh', () => {
    ready();
    const result: MissionResult = {
      outcome: { kind: 'won', reason: 'bridgesDown' },
      since: 0,
      at: 2000,
      held: 100,
      card: { terms: [{ kind: 'secondsLeft', count: 200, points: 1000 }], total: 1000, tier: 'bronze' },
      counts: {
        start: { defender: 6, attacker: 0 },
        arrived: 10,
        lost: 0,
        retaken: 0,
        spent: { defender: 0, attacker: 0 },
        strikes: { defender: 0, attacker: 0 },
        blown: 1,
      },
      moments: [],
    };
    snapshot(4, { ...bridge(0, true), phase: 'resolved', outcome: { kind: 'won', reason: 'bridgesDown' } }, [
      { kind: 'missionResolved', result },
    ]);
    expect(useViewModel.getState().debrief?.title).toBe('The bridges were down at 1:40');
    expect(useViewModel.getState().debrief?.tier).toBe('bronze');
    expect(resolved).toEqual([result]);
    ready();
    expect(useViewModel.getState().objective).toBeUndefined();
    expect(useViewModel.getState().radio).toEqual([]);
  });
});
