// The player's settings, stored under `zeroline.settings`: the volumes and mute, key hints,
// render quality, the frame meter. Anything unreadable falls back to the default, field by field.
import { DEFAULT_SETTINGS, type Settings } from '../state/store';
import { type Persist, readJson } from './persist';

export const SETTINGS_KEY = 'zeroline.settings';

export function loadSettings(persist: Persist): Settings {
  const stored = readJson(persist, SETTINGS_KEY);
  const raw = typeof stored === 'object' && stored !== null ? (stored as Record<string, unknown>) : {};
  return {
    volume: percent(raw.volume, DEFAULT_SETTINGS.volume),
    effects: percent(raw.effects, DEFAULT_SETTINGS.effects),
    music: percent(raw.music, DEFAULT_SETTINGS.music),
    sound: raw.sound === 'on' || raw.sound === 'off' ? raw.sound : DEFAULT_SETTINGS.sound,
    keyHints: raw.keyHints === 'hide' || raw.keyHints === 'show' ? raw.keyHints : DEFAULT_SETTINGS.keyHints,
    quality: raw.quality === 'low' || raw.quality === 'high' ? raw.quality : DEFAULT_SETTINGS.quality,
    frameMeter: raw.frameMeter === 'show' || raw.frameMeter === 'hide' ? raw.frameMeter : DEFAULT_SETTINGS.frameMeter,
  };
}

export function saveSettings(persist: Persist, settings: Settings): void {
  persist.write(SETTINGS_KEY, JSON.stringify(settings));
}

/** A stored volume, 0–100, or the default. */
function percent(value: unknown, fallback: number): number {
  const v = typeof value === 'number' && Number.isFinite(value) ? value : fallback;
  return Math.round(Math.min(100, Math.max(0, v)));
}
