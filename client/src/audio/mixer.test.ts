import { describe, expect, it } from 'vitest';
import type { PresentationEvent, TickEvents } from '../bridge/protocol';
import { type CueContext, uiCue } from './cues';
import { type MixInput, Mixer } from './mixer';
import { testBank } from './testBank';

const CTX: CueContext = {
  player: 'defender',
  ticksPerSecond: 20,
  weapons: ['rifle'],
  units: ['rifle_squad', 'apc'],
  abilities: [{ id: 'artillery', warning: 8 }],
  destructibles: [],
};
const VIEW = { x: 0, y: 0, width: 200, height: 200 };
const MIDDLE = { x: 100, y: 100 };

const mine = (x = 100): PresentationEvent => ({ kind: 'explosion', at: { x, y: 100 }, radius: 8, from: { kind: 'mine', structure: 0 } });
const shot = (x: number, side: 'defender' | 'attacker' = 'defender'): PresentationEvent => ({ kind: 'shot', from: { x, y: 100 }, to: { x: x + 50, y: 100 }, weapon: 0, side, hit: false });
const broke = (side: 'defender' | 'attacker'): PresentationEvent => ({ kind: 'squadBroke', squad: { index: 0, version: 0 }, side, unit: 0, at: MIDDLE });
const strike: PresentationEvent = { kind: 'strikeCalled', side: 'attacker', ability: 0, at: MIDDLE };

function mixer(patch?: Record<string, unknown>) {
  const m = new Mixer(testBank(patch), () => 0.5);
  m.setContext(CTX);
  return m;
}

function input(over: Partial<MixInput> & { at?: number; events?: TickEvents[] }): MixInput {
  return { nowMs: over.nowMs ?? 1000, tick: over.tick ?? 100, speed: 1, scene: 'battle', music: 'assault', view: VIEW, events: [], sources: [], ...over };
}

const at = (tick: number, ...events: PresentationEvent[]): TickEvents[] => [{ tick, events }];

describe('the mixer', () => {
  it('plays 40 mines going off together as a few', () => {
    const frame = mixer().frame(input({ events: at(100, ...Array.from({ length: 40 }, () => mine())) }));
    expect(frame.voices.filter((v) => v.sound === 'mine')).toHaveLength(4);
  });

  it('gives the voices left to the more important sounds', () => {
    const frame = mixer({ maxVoices: 1 }).frame(input({ events: at(100, shot(100), shot(101), broke('defender')) }));
    expect(frame.voices.map((v) => v.sound)).toEqual(['broke']);
  });

  it('keeps a sound from starting again within its cooldown, in real time', () => {
    const m = mixer();
    expect(m.frame(input({ nowMs: 1000, events: at(100, shot(100)) })).voices).toHaveLength(1);
    expect(m.frame(input({ nowMs: 1030, tick: 101, events: at(101, shot(100)) })).voices).toHaveLength(0);
    expect(m.frame(input({ nowMs: 1100, tick: 102, events: at(102, shot(100)) })).voices).toHaveLength(1);
  });

  it('plays the loudest shot groups one by one, the enemy a little lower', () => {
    const frame = mixer().frame(input({ events: at(100, shot(100), shot(60, 'attacker'), shot(5)) }));
    expect(frame.voices.map((v) => [v.sound, v.rate])).toEqual([
      ['rifle', 1],
      ['rifle', 0.9],
    ]);
    expect(frame.loops.find((l) => l.key === 'fire')?.gain).toBeGreaterThan(0);
  });

  it('starts an enemy strike warning its lead before the first impact', () => {
    const m = mixer();
    // Called at tick 100, landing 8 s later (tick 260); the whistle leads by 2 s.
    expect(m.frame(input({ tick: 100, events: at(100, strike) })).voices).toEqual([]);
    expect(m.frame(input({ nowMs: 2000, tick: 219 })).voices).toEqual([]);
    const frame = m.frame(input({ nowMs: 3000, tick: 220 }));
    expect(frame.voices.map((v) => v.sound)).toEqual(['whistle']);
    expect(frame.duck).toBe(0.5);
  });

  it('forgets the warnings of a battle that restarted', () => {
    const m = mixer();
    m.frame(input({ tick: 100, events: at(100, strike) }));
    m.frame(input({ nowMs: 2000, tick: 5 }));
    expect(m.frame(input({ nowMs: 3000, tick: 300 })).voices).toEqual([]);
  });

  it('is silent where the JSON says so: the enemy breaking', () => {
    expect(mixer().frame(input({ events: at(100, broke('attacker')) })).voices).toEqual([]);
    expect(mixer().frame(input({ events: at(100, broke('defender')) })).voices.map((v) => v.sound)).toEqual(['broke']);
  });

  it('keeps the radio quiet over a menu, but not the battle behind it', () => {
    const frame = mixer().frame(input({ scene: 'menu', events: at(100, broke('defender'), mine()) }));
    expect(frame.voices.map((v) => v.sound)).toEqual(['mine']);
  });

  it('fades every loop while paused', () => {
    const m = mixer();
    const playing = m.frame(input({ sources: [{ key: 'unit:apc', at: MIDDLE }] }));
    expect(playing.loops.find((l) => l.key === 'ambient:wind')?.gain).toBe(0.5);
    expect(playing.loops.find((l) => l.key === 'unit:apc')?.gain).toBeGreaterThan(0.5);
    const paused = m.frame(input({ nowMs: 1100, scene: 'paused', sources: [{ key: 'unit:apc', at: MIDDLE }] }));
    expect(paused.loops.every((l) => l.gain === 0)).toBe(true);
  });

  it('hums for what is on the map, louder near the camera', () => {
    const m = mixer();
    const near = m.frame(input({ sources: [{ key: 'unit:apc', at: MIDDLE }] })).loops.find((l) => l.key === 'unit:apc');
    const far = m.frame(input({ nowMs: 1100, sources: [{ key: 'unit:apc', at: { x: 900, y: 100 } }] })).loops.find((l) => l.key === 'unit:apc');
    const none = m.frame(input({ nowMs: 1200 })).loops.find((l) => l.key === 'unit:apc');
    expect(near?.gain).toBeGreaterThan(far?.gain ?? 1);
    expect(far?.pan).toBeGreaterThan(0);
    expect(none?.gain).toBe(0);
  });

  it('plays the interface flat at the next frame', () => {
    const m = mixer();
    m.cue(uiCue('click'));
    const frame = m.frame(input({ view: { x: 5000, y: 5000, width: 100, height: 100 } }));
    expect(frame.voices).toMatchObject([{ sound: 'click', gain: 1, pan: 0 }]);
    expect(m.frame(input({ nowMs: 1100 })).voices).toEqual([]);
  });
});

describe('the music', () => {
  const decoded = () => {
    const m = mixer();
    for (const file of ['m/menu.ogg', 'm/battle-1.ogg', 'm/battle-2.ogg']) m.setDuration(file, 10);
    return m;
  };

  it('waits for a file to be decoded', () => {
    expect(mixer().frame(input({})).music).toBeUndefined();
  });

  it("plays a track of the slot to its end, then another, crossing a fade before it ends", () => {
    const m = decoded();
    const first = m.frame(input({ nowMs: 1000 })).music;
    expect(first).toEqual({ id: 1, slot: 'assault', file: 'm/battle-2.ogg', gain: 0.5 });
    expect(m.frame(input({ nowMs: 9900 })).music).toBe(first);
    expect(m.frame(input({ nowMs: 10000 })).music).toEqual({ id: 2, slot: 'assault', file: 'm/battle-1.ogg', gain: 0.5 });
  });

  it('changes with the slot, and is silent for a slot without tracks', () => {
    const m = decoded();
    m.frame(input({ nowMs: 1000 }));
    expect(m.frame(input({ nowMs: 1100, music: 'menu' })).music).toMatchObject({ id: 2, file: 'm/menu.ogg', gain: 1 });
    expect(m.frame(input({ nowMs: 1200, music: 'debrief' })).music).toBeUndefined();
  });

  it('starts the same file again as a new track when the slot has only one', () => {
    const m = decoded();
    const first = m.frame(input({ music: 'menu' })).music;
    const next = m.frame(input({ nowMs: 1000 + 9000, music: 'menu' })).music;
    expect(next?.file).toBe(first?.file);
    expect(next?.id).not.toBe(first?.id);
  });
});
