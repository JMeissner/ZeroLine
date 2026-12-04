import { beforeEach, describe, expect, it } from 'vitest';
import { FakeSimClient } from '../../bridge/FakeSimClient';
import { decodeSectors } from '../../bridge/mapGrid';
import { type Command, FAST_FORWARD } from '../../bridge/protocol';
import { testSnapshot } from '../../bridge/testSnapshots';
import type { MissionView, TutorialView } from '../../state/store';
import { context, script } from './fixture';
import { parseTutorial } from './script';
import { sectorBoxes } from './targets';
import { keyAllowed, TutorialWire } from './wire';

const DEPLOY_A: Command = { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'newZone', area: { x: 2, y: 1, width: 2, height: 2 } } } };
const DEPLOY_B: Command = { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'newZone', area: { x: 14, y: 1, width: 2, height: 2 } } } };
const START: Command = { player: 0, order: { kind: 'startAssault' } };

describe('the tutorial, wired', () => {
  let sim: FakeSimClient;
  let held: boolean[];
  let shown: TutorialView[];
  let looks: { x: number; y: number }[];
  let finished: number;
  let wire: TutorialWire;
  const view = () => shown.at(-1);

  beforeEach(() => {
    sim = new FakeSimClient();
    held = [];
    shown = [];
    looks = [];
    finished = 0;
    const ctx = context();
    const sectors = decodeSectors(ctx.map);
    wire = new TutorialWire({
      script: parseTutorial(script(), ctx),
      ground: { map: ctx.map, sectors, boxes: sectorBoxes(sectors, ctx.map.sectors.length) },
      options: { fastWatch: false },
      flow: { hold: (h) => held.push(h) },
      sim,
      view: { setTutorial: (t) => shown.push(t) },
      camera: { lookAt: (p) => looks.push(p) },
      tools: { putAway: () => {} },
      // The whole 40 × 8 m map on 400 × 80 px.
      look: () => ({ camera: { x: 0, y: 0, width: 40, height: 8 }, viewport: { x: 0, y: 0, width: 400, height: 80 } }),
      measure: (anchor) => (anchor === 'palette.rifle_squad' ? { x: 10, y: 10, width: 100, height: 20 } : undefined),
      later: (f) => f(),
      onFinished: () => (finished += 1),
    });
    wire.start();
  });

  /** The gated sim, as `start.ts` makes it. */
  const send = (commands: Command[]) => {
    const passed = wire.gate(commands);
    if (passed.length > 0) sim.send(passed);
  };
  const snapshot = (tick: number, phase: 'prep' | 'assault' = 'prep') => wire.observe(testSnapshot(tick, { phase }), []);

  it('reads no snapshot until its battle is ready', () => {
    snapshot(0);
    expect(view()).toEqual({ kind: 'running', pace: 'normal' });
    wire.ready();
    snapshot(1);
    expect(view()).toMatchObject({ kind: 'card', card: { id: 'hello' } });
  });

  it('never lets a dropped command reach the sim, and shows the hint', () => {
    wire.ready();
    snapshot(0);
    wire.next();
    expect(view()).toMatchObject({ kind: 'card', card: { id: 'rifle', lock: 'locked' } });
    send([DEPLOY_B, START]);
    expect(sim.sent).toEqual([]);
    expect(view()).toMatchObject({ kind: 'card', card: { problem: 'Drag a zone in A.' } });
    send([DEPLOY_A]);
    expect(sim.sent).toEqual([DEPLOY_A]);
  });

  it('cuts holes for the card and moves the camera to its map target', () => {
    wire.ready();
    snapshot(0);
    wire.next();
    const card = view();
    expect(card?.kind === 'card' && card.holes).toEqual([
      { x: 2, y: 2, width: 116, height: 36 },
      { x: -8, y: -8, width: 216, height: 96 },
    ]);
    expect(looks.at(-1)).toEqual({ x: 10, y: 4 });
    expect(wire.blocks({ x: 300, y: 40 })).toBe(true);
    expect(wire.blocks({ x: 50, y: 20 })).toBe(false);
  });

  it('holds the clock for a card in the assault and fast-forwards a wait', () => {
    wire.ready();
    snapshot(0);
    wire.next();
    send([DEPLOY_A]);
    snapshot(1);
    send([START]);
    expect(held.at(-1)).toBe(false);
    snapshot(2, 'assault');
    expect(held.at(-1)).toBe(true);
    expect(wire.ownsSpeed()).toBe(true);
    wire.next();
    expect(held.at(-1)).toBe(false);
    expect(sim.speeds.at(-1)).toBe(FAST_FORWARD);
    expect(view()).toEqual({ kind: 'running', pace: 'fast' });
  });

  it('puts the speed back when it stops in the middle of a fast-forward', () => {
    wire.ready();
    snapshot(0);
    wire.next();
    send([DEPLOY_A]);
    snapshot(1);
    send([START]);
    snapshot(2, 'assault');
    wire.next();
    wire.stop();
    expect(sim.speeds.at(-1)).toBe(1);
    expect(view()).toEqual({ kind: 'off' });
    send([DEPLOY_B]);
    expect(sim.sent.at(-1)).toEqual(DEPLOY_B);
  });

  it('marks the tutorial finished at its last card', () => {
    wire.ready();
    wire.observe(testSnapshot(0, { phase: 'resolved' }), []);
    expect(view()).toMatchObject({ kind: 'card', card: { id: 'medal' } });
    wire.next();
    expect(view()).toMatchObject({ kind: 'card', card: { id: 'end', act: 'end' } });
    expect(finished).toBe(1);
  });
});

describe('the keys a locked card allows', () => {
  const MISSION = {
    phase: 'prep',
    units: [{ index: 0 }, { index: 2 }],
    structures: [{ index: 0 }],
  } as unknown as MissionView;

  it('lets everything through without a locked card', () => {
    expect(keyAllowed({ kind: 'startAssault' }, undefined, MISSION, [])).toBe(true);
  });

  it('lets the menu, Esc and the expected palette slot through, nothing else', () => {
    const deploy = { kind: 'deploy' as const, unit: 2, in: undefined, building: undefined };
    expect(keyAllowed({ kind: 'menu' }, deploy, MISSION, [])).toBe(true);
    expect(keyAllowed({ kind: 'cancel' }, deploy, MISSION, [])).toBe(true);
    expect(keyAllowed({ kind: 'slot', index: 1 }, deploy, MISSION, [])).toBe(true);
    expect(keyAllowed({ kind: 'slot', index: 0 }, deploy, MISSION, [])).toBe(false);
    expect(keyAllowed({ kind: 'startAssault' }, deploy, MISSION, [])).toBe(false);
    expect(keyAllowed({ kind: 'sell' }, deploy, MISSION, [])).toBe(false);
    const build = { kind: 'build' as const, structure: 0, in: undefined };
    expect(keyAllowed({ kind: 'slot', index: 2 }, build, MISSION, [])).toBe(true);
    expect(keyAllowed({ kind: 'turn' }, build, MISSION, [])).toBe(true);
  });

  it('lets the expected ability’s key through in the assault', () => {
    const assault = { ...MISSION, phase: 'assault' } as MissionView;
    const cast = { kind: 'useAbility' as const, ability: 4, in: undefined };
    expect(keyAllowed({ kind: 'slot', index: 1 }, cast, assault, [3, 4])).toBe(true);
    expect(keyAllowed({ kind: 'slot', index: 0 }, cast, assault, [3, 4])).toBe(false);
    expect(keyAllowed({ kind: 'faster' }, cast, assault, [3, 4])).toBe(false);
  });
});
