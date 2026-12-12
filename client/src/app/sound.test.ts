import { describe, expect, it } from 'vitest';
import type { Clock } from '../bridge/protocol';
import { NO_SUPPLIES } from '../bridge/snapshot';
import type { Screen, SimView } from '../state/store';
import { musicSlot, sceneOf, storeCues } from './sound';

const battle = (overlay: 'none' | 'pause' | 'settings' | 'radioLog'): Screen => ({ kind: 'battle', mission: 'river-town', mode: 'mission', overlay });
const running: Clock = { kind: 'running', speed: 1 };
const sim = (speed: 1 | 2): SimView => ({ kind: 'running', mapName: 'river-town', tick: 0, agentCount: 0, clock: { kind: 'running', speed }, stepMs: 0 });

describe('the sound scene', () => {
  it('is the battle in front, a menu over it, or a pause', () => {
    expect(sceneOf(battle('none'), running)).toBe('battle');
    expect(sceneOf(battle('radioLog'), running)).toBe('battle');
    expect(sceneOf(battle('pause'), running)).toBe('paused');
    expect(sceneOf(battle('none'), { kind: 'paused', speed: 1 })).toBe('paused');
    expect(sceneOf({ kind: 'title', overlay: 'none' }, running)).toBe('menu');
    expect(sceneOf({ kind: 'debrief', mission: 'river-town', mode: 'mission' }, running)).toBe('menu');
  });
});

describe('the interface sounds', () => {
  const base = { screen: battle('none'), tool: { kind: 'select' } as const, sim: sim(1), supplies: NO_SUPPLIES };

  it('arm an ability, open and close the pause menu, and change the speed', () => {
    expect(storeCues(base, { ...base, tool: { kind: 'ability', ability: 0 } })).toEqual(['arm']);
    expect(storeCues(base, { ...base, screen: battle('pause') })).toEqual(['pause']);
    expect(storeCues({ ...base, screen: battle('pause') }, base)).toEqual(['resume']);
    expect(storeCues(base, { ...base, sim: sim(2) })).toEqual(['speed']);
    expect(storeCues(base, { ...base, supplies: { left: 12, earned: 12, spent: 0 } })).toEqual(['supplies']);
    expect(storeCues(base, base)).toEqual([]);
  });
});

describe('the music slot', () => {
  it('follows the screen and the phase', () => {
    expect(musicSlot({ kind: 'title', overlay: 'none' }, undefined)).toBe('menu');
    expect(musicSlot({ kind: 'missions' }, 'prep')).toBe('menu');
    expect(musicSlot({ kind: 'briefing', mission: 'river-town' }, 'prep')).toBe('prep');
    expect(musicSlot(battle('none'), 'prep')).toBe('prep');
    expect(musicSlot(battle('pause'), 'assault')).toBe('assault');
    expect(musicSlot(battle('none'), undefined)).toBe('assault');
    expect(musicSlot(battle('none'), 'resolved')).toBe('debrief');
    expect(musicSlot({ kind: 'debrief', mission: 'river-town', mode: 'mission' }, 'resolved')).toBe('debrief');
  });
});
