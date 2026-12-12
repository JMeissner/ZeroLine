import { readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import abilities from '../../../content/abilities.json';
import sounds from '../../../content/sounds.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import type { PresentationEvent } from '../bridge/protocol';
import { bankFiles, parseSounds, resolveCue, SoundsError } from './bank';

const DIR = fileURLToPath(new URL('../../../content/sounds/', import.meta.url));
const ON_DISK = readdirSync(DIR, { recursive: true, encoding: 'utf8' })
  .map((f) => f.replaceAll('\\', '/'))
  .filter((f) => f.endsWith('.ogg'));

/** Every event kind: a new one fails to compile here until it's given a cue or a silence. */
const EVENT_KINDS: Record<PresentationEvent['kind'], true> = {
  commandRejected: true,
  commanderRejected: true,
  demolished: true,
  shot: true,
  airShot: true,
  aircraftDowned: true,
  aircraftSpotted: true,
  aircraftCrashed: true,
  killed: true,
  explosion: true,
  channel: true,
  squadDestroyed: true,
  squadBroke: true,
  squadRallied: true,
  garrisoned: true,
  squadLanded: true,
  squadRecruited: true,
  liftMissed: true,
  jumped: true,
  assaultStarted: true,
  squadWithdrawn: true,
  sectorTaken: true,
  waveArrived: true,
  intel: true,
  strikeCalled: true,
  wired: true,
  defense: true,
  missionResolved: true,
};

describe('content/sounds.json', () => {
  const bank = parseSounds(sounds, ON_DISK);

  it('parses, and every file it names is in content/sounds/', () => {
    for (const file of bankFiles(bank)) expect(ON_DISK).toContain(file);
  });

  it('gives every event a sound or a deliberate silence', () => {
    // Shots are keyed by weapon (below), the rest by kind, maybe with a qualifier.
    const keys = Object.keys(bank.cues);
    for (const kind of Object.keys(EVENT_KINDS).filter((k) => k !== 'shot')) {
      expect(keys.some((k) => k === kind || k.startsWith(`${kind}:`)), kind).toBe(true);
    }
  });

  it('gives every weapon a shot, and every ability that strikes an explosion', () => {
    for (const w of weapons) expect(resolveCue(bank, [`shot:${w.id}`]).length, w.id).toBeGreaterThan(0);
    for (const a of abilities.filter((a) => a.look !== 'drone')) {
      expect(resolveCue(bank, [`explosion:${a.id}`, 'explosion:ability']).length, a.id).toBeGreaterThan(0);
    }
  });

  it('names only units and abilities that exist', () => {
    const ids = new Set([...units.map((u) => u.id), ...abilities.map((a) => a.id), ...weapons.map((w) => w.id)]);
    const named = [...Object.keys(bank.cues), ...Object.keys(bank.loops)].flatMap((k) => {
      const [kind, id] = k.split(':');
      return ['shot', 'killed', 'strikeCalled', 'unit', 'strike'].includes(kind ?? '') && id && !['own', 'enemy'].includes(id) ? [id] : [];
    });
    for (const id of named) expect(ids.has(id), id).toBe(true);
  });

  it('has music for every slot', () => {
    expect(Object.keys(bank.music.slots).sort()).toEqual(['assault', 'debrief', 'menu', 'prep']);
    for (const slot of Object.values(bank.music.slots)) expect(slot.files.length).toBeGreaterThan(0);
  });
});

describe('a bank', () => {
  const minimal = (patch: Record<string, unknown> = {}) => ({
    maxVoices: 8,
    categories: { shot: { priority: 1, voices: 4 } },
    sounds: { crack: { category: 'shot', files: 'shots/crack-*.ogg' } },
    cues: { 'shot:rifle': 'crack', killed: null },
    loops: { fire: { category: 'shot', file: 'loops/fire.ogg' } },
    space: { pan: 1, edgeGain: 0.7, offscreenFalloff: 1, offscreenFloor: 0.05, nearView: 100, farView: 1000, zoomQuiet: 0.5, zoomMuffle: 0.5, distanceMuffle: 0.5, clearHz: 20000, muffledHz: 800, audible: 0.01 },
    firefight: { loop: 'fire', individual: 2, grid: 4, shotsForHalf: 10, smoothSeconds: 1 },
    explosions: { radius: 8, exponent: 0.3, minRate: 0.5, maxRate: 1.5 },
    music: { fadeSeconds: 1, duck: 0.5, slots: {} },
    menu: { muffledHz: 600, gain: 0.4 },
    ...patch,
  });
  const files = ['shots/crack-1.ogg', 'shots/crack-2.ogg', 'shots/crack-10.ogg', 'loops/fire.ogg'];

  it('expands a pattern to every variant there, in number order', () => {
    expect(parseSounds(minimal(), files).sounds.crack?.files).toEqual(['shots/crack-1.ogg', 'shots/crack-2.ogg', 'shots/crack-10.ogg']);
  });

  it('takes the first cue key it knows; null is a silence that stops the search', () => {
    const bank = parseSounds(minimal(), files);
    expect(resolveCue(bank, ['shot:rifle:enemy', 'shot:rifle', 'shot'])).toEqual(['crack']);
    expect(resolveCue(bank, ['killed:apc', 'killed'])).toEqual([]);
    expect(resolveCue(bank, ['nothing'])).toEqual([]);
  });

  it('names the field of a problem', () => {
    expect(() => parseSounds(minimal({ cues: { x: 'nope' } }), files)).toThrow(new SoundsError('cues.x: no sound "nope"'));
    expect(() => parseSounds(minimal({ sounds: { crack: { category: 'shot', files: ['gone.ogg'] } } }), files)).toThrow('sounds.crack.files: no file content/sounds/gone.ogg');
    expect(() => parseSounds(minimal({ sounds: { crack: { category: 'boom', files: 'shots/crack-1.ogg' } } }), files)).toThrow('sounds.crack.category: no category "boom"');
  });
});
