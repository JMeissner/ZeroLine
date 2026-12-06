// A small bank for the audio tests, independent of the shipped tuning.
import { parseSounds, type SoundBank } from './bank';

export const TEST_FILES = ['s/shot-1.ogg', 's/shot-2.ogg', 's/mine.ogg', 's/whistle.ogg', 's/radio.ogg', 's/click.ogg', 'l/fire.ogg', 'l/wind.ogg', 'l/engine.ogg', 'm/menu.ogg', 'm/battle-1.ogg', 'm/battle-2.ogg'];

export function testBank(patch: Record<string, unknown> = {}): SoundBank {
  return parseSounds(
    {
      maxVoices: 32,
      categories: {
        warning: { priority: 6, voices: 3, cooldownMs: 500, inMenus: 'silent', ducks: true },
        explosion: { priority: 4, voices: 4, inMenus: 'muffled', spatial: true },
        radio: { priority: 3, voices: 2, cooldownMs: 300, inMenus: 'silent' },
        shot: { priority: 2, voices: 10, cooldownMs: 70, inMenus: 'muffled', spatial: true },
        ui: { priority: 1, voices: 4, inMenus: 'clear' },
        ambient: { priority: 0, voices: 0 },
      },
      sounds: {
        rifle: { category: 'shot', files: 's/shot-*.ogg' },
        mine: { category: 'explosion', files: 's/mine.ogg' },
        whistle: { category: 'warning', files: 's/whistle.ogg', spatial: true, lead: 2 },
        broke: { category: 'radio', files: 's/radio.ogg' },
        click: { category: 'ui', files: 's/click.ogg' },
      },
      cues: {
        'shot:rifle': 'rifle',
        'explosion:mine': 'mine',
        'strikeCalled:artillery:enemy': 'whistle',
        'squadBroke:own': 'broke',
        'squadBroke:enemy': null,
        'ui:click': 'click',
        'command:deploy': 'click',
      },
      loops: {
        'ambient:wind': { category: 'ambient', file: 'l/wind.ogg', gain: 0.5 },
        fire: { category: 'ambient', file: 'l/fire.ogg' },
        'unit:apc': { category: 'ambient', file: 'l/engine.ogg' },
      },
      space: { pan: 1, edgeGain: 0.7, offscreenFalloff: 1, offscreenFloor: 0.05, nearView: 100, farView: 1000, zoomQuiet: 0.5, zoomMuffle: 0.5, distanceMuffle: 0.5, clearHz: 20000, muffledHz: 800, audible: 0.01 },
      firefight: { loop: 'fire', individual: 2, grid: 4, shotsForHalf: 10, smoothSeconds: 1, enemyRate: 0.9 },
      explosions: { radius: 8, exponent: 0.5, minRate: 0.5, maxRate: 1.5 },
      music: { fadeSeconds: 1, duck: 0.5, slots: { menu: { files: ['m/menu.ogg'] }, assault: { files: 'm/battle-*.ogg', gain: 0.5 } } },
      menu: { muffledHz: 600, gain: 0.4 },
      ...patch,
    },
    TEST_FILES,
  );
}
