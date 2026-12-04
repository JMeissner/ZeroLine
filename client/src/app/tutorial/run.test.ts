import { describe, expect, it } from 'vitest';
import { decodeSectors } from '../../bridge/mapGrid';
import type { Command } from '../../bridge/protocol';
import { type Ground, matches } from './facts';
import { context, quiet, script } from './fixture';
import { TutorialRunner } from './run';
import { parseTutorial } from './script';

const TPS = 20;
const DEPLOY_A: Command = { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'newZone', area: { x: 2, y: 1, width: 2, height: 2 } } } };
const DEPLOY_B: Command = { player: 0, order: { kind: 'deploy', unit: 0, to: { kind: 'newZone', area: { x: 14, y: 1, width: 2, height: 2 } } } };
const START: Command = { player: 0, order: { kind: 'startAssault' } };
const BARRAGE: Command = { player: 0, order: { kind: 'useAbility', ability: 0, target: { kind: 'point', at: { x: 30, y: 4 } } } };

function runner(options = { fastWatch: false }): TutorialRunner {
  const ctx = context();
  const ground: Ground = { map: ctx.map, sectors: decodeSectors(ctx.map) };
  return new TutorialRunner(parseTutorial(script(), ctx), ground, options);
}

/** A runner at the `barrage` card: through prep, the wait ending at its max, the lost
 * card skipped. */
function atBarrage(): TutorialRunner {
  const r = runner();
  r.observe(quiet(0));
  r.next();
  r.sent(DEPLOY_A);
  r.observe(quiet(1));
  r.sent(START);
  r.observe(quiet(2, 'assault'));
  r.next();
  r.observe(quiet(2 + 10 * TPS, 'assault'));
  r.observe(quiet(2 + 12 * TPS, 'assault'));
  return r;
}

describe('the tutorial runner', () => {
  it('shows the first card once the battle is there, and a read card waits for Next', () => {
    const r = runner();
    expect(r.output().card).toBeUndefined();
    const out = r.observe(quiet(0));
    expect(out.card).toMatchObject({ id: 'hello', n: 1, of: 9, act: 'read', lock: 'open' });
    expect(out.clock).toBe('normal');
    expect(r.observe(quiet(5)).card?.id).toBe('hello');
    expect(r.next().card?.id).toBe('rifle');
  });

  it('drops a command that isn’t the step’s, and shows the hint', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    expect(r.output().card).toMatchObject({ id: 'rifle', act: 'do', lock: 'locked', problem: undefined });
    expect(r.sent(DEPLOY_B)).toBe(false);
    expect(r.sent(START)).toBe(false);
    expect(r.output().card?.problem).toBe('Drag a zone in A.');
    expect(r.next().card?.id).toBe('rifle');
  });

  it('lets the matching command through and moves on when the sim takes it', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    expect(r.sent(DEPLOY_A)).toBe(true);
    expect(r.output()).toEqual({ clock: 'normal', card: undefined, show: [] });
    expect(r.observe(quiet(1)).card?.id).toBe('go');
  });

  it('brings the card back with the sim’s reason when it refuses', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    r.sent(DEPLOY_A);
    const out = r.observe({ ...quiet(1), rejected: [{ command: structuredClone(DEPLOY_A), reason: 'Not enough budget' }] });
    expect(out.card).toMatchObject({ id: 'rifle', problem: 'Not enough budget' });
  });

  it('lets anything pass on an open step', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    r.sent(DEPLOY_A);
    r.observe(quiet(1));
    expect(r.sent(DEPLOY_B)).toBe(true);
    expect(r.output().card?.id).toBe('go');
    expect(r.sent(START)).toBe(true);
    expect(r.observe(quiet(2, 'assault')).card?.id).toBe('wait');
  });

  it('holds the clock for a card in the assault, fast-forwards to `until`, then watches at 1x', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    r.sent(DEPLOY_A);
    r.observe(quiet(1));
    r.sent(START);
    expect(r.observe(quiet(2, 'assault')).clock).toBe('held');
    expect(r.next().clock).toBe('fast');
    expect(r.observe(quiet(40, 'assault')).clock).toBe('fast');
    const taken = { ...quiet(41, 'assault'), taken: [{ sector: 0, by: 'attacker' as const }], lost: [0], lastLost: 0 };
    expect(r.observe(taken).clock).toBe('normal');
    expect(r.observe({ ...taken, taken: [], tick: 41 + 2 * TPS - 1 }).card).toBeUndefined();
    const lost = r.observe({ ...taken, taken: [], tick: 41 + 2 * TPS });
    expect(lost.card?.id).toBe('lost');
    expect(lost.show).toEqual([{ kind: 'lost' }]);
  });

  it('ends a wait at its max, and skips a step whose `when` doesn’t hold', () => {
    expect(atBarrage().output().card?.id).toBe('barrage');
  });

  it('waits for its own cast to land', () => {
    const r = atBarrage();
    expect(r.sent(BARRAGE)).toBe(true);
    const at = 2 + 12 * TPS + 1;
    r.observe({ ...quiet(at, 'assault'), strikes: [{ ability: 0, landing: false }] });
    expect(r.output().clock).toBe('fast');
    r.observe({ ...quiet(at + 20, 'assault'), strikes: [{ ability: 0, landing: false }] });
    expect(r.output().clock).toBe('fast');
    expect(r.observe({ ...quiet(at + 160, 'assault'), strikes: [{ ability: 0, landing: true }] }).card?.id).toBe('rest');
  });

  it('runs at the player’s pace until the end, then shows the debrief’s cards', () => {
    const r = atBarrage();
    r.sent(BARRAGE);
    r.observe(quiet(300, 'assault'));
    r.observe(quiet(301, 'assault'));
    expect(r.next().clock).toBe('player');
    expect(r.observe(quiet(400, 'resolved')).card?.id).toBe('medal');
    expect(r.next().card).toMatchObject({ id: 'end', act: 'end' });
    expect(r.next().card?.id).toBe('end');
  });

  it('jumps to the debrief when the battle ends in the middle of a step', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    r.sent(DEPLOY_A);
    r.observe(quiet(1));
    r.sent(START);
    r.observe(quiet(2, 'assault'));
    r.next();
    expect(r.observe(quiet(30, 'resolved')).card?.id).toBe('medal');
  });

  it('runs every watch fast at ?tutorial=fast', () => {
    const r = runner({ fastWatch: true });
    r.observe(quiet(0));
    r.next();
    r.sent(DEPLOY_A);
    r.observe(quiet(1));
    r.sent(START);
    r.observe(quiet(2, 'assault'));
    r.next();
    expect(r.observe({ ...quiet(3, 'assault'), taken: [{ sector: 0, by: 'attacker' }] }).clock).toBe('fast');
  });

  it('shows nothing and lets everything through after Leave', () => {
    const r = runner();
    r.observe(quiet(0));
    r.next();
    expect(r.leave()).toEqual({ clock: 'player', card: undefined, show: [] });
    expect(r.sent(DEPLOY_B)).toBe(true);
    expect(r.observe(quiet(5)).card).toBeUndefined();
  });
});

describe('matching an order', () => {
  it('takes a squad that holds a zone moving with it, the way the step asks', () => {
    const ctx = context();
    const ground = { map: ctx.map, sectors: decodeSectors(ctx.map) };
    const squad = { index: 0, version: 1 };
    const assault = { kind: 'assault' as const, in: { kind: 'sector' as const, sector: 1 } };
    const relocate = (approach: 'advance' | 'assault', x: number): Command => ({ player: 0, order: { kind: 'relocate', squad, to: { x, y: 4 }, approach } });
    expect(matches(assault, relocate('assault', 30), quiet(0), ground)).toBe(true);
    expect(matches(assault, relocate('advance', 30), quiet(0), ground)).toBe(false);
    expect(matches(assault, relocate('assault', 5), quiet(0), ground)).toBe(false);
    expect(matches(assault, { player: 0, order: { kind: 'assault', squad, to: { x: 30, y: 4 } } }, quiet(0), ground)).toBe(true);
  });
});
