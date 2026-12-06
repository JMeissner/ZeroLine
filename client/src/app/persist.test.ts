import { describe, expect, it } from 'vitest';
import { DEFAULT_SETTINGS } from '../state/store';
import { localPersist, memoryPersist } from './persist';
import { BEST_KEY, loadBest, loadTutorialProgress, recordMedal, recordTutorialDone, TUTORIAL_KEY } from './progress';
import { loadSettings, SETTINGS_KEY, saveSettings } from './settings';

describe('settings', () => {
  it('are the defaults when nothing is stored, or garbage', () => {
    expect(loadSettings(memoryPersist())).toEqual(DEFAULT_SETTINGS);
    expect(loadSettings(memoryPersist({ [SETTINGS_KEY]: '{not json' }))).toEqual(DEFAULT_SETTINGS);
    expect(loadSettings(memoryPersist({ [SETTINGS_KEY]: '[1,2]' }))).toEqual(DEFAULT_SETTINGS);
    expect(loadSettings(memoryPersist({ [SETTINGS_KEY]: '{"volume":"loud","effects":null,"music":"x","sound":"mute","keyHints":"maybe","quality":3,"frameMeter":"on"}' }))).toEqual(
      DEFAULT_SETTINGS,
    );
  });

  it('keep what reads, field by field, and clamp the volumes', () => {
    const persist = memoryPersist({ [SETTINGS_KEY]: '{"volume":140,"music":-5,"sound":"off","keyHints":"hide"}' });
    expect(loadSettings(persist)).toEqual({ ...DEFAULT_SETTINGS, volume: 100, music: 0, sound: 'off', keyHints: 'hide' });
  });

  it('round-trip', () => {
    const persist = memoryPersist();
    const settings = { volume: 35, effects: 70, music: 20, sound: 'off', keyHints: 'hide', quality: 'low', frameMeter: 'show' } as const;
    saveSettings(persist, settings);
    expect(loadSettings(persist)).toEqual(settings);
  });

  it('survive a storage that throws', () => {
    const broken = {
      getItem: () => {
        throw new Error('denied');
      },
      setItem: () => {
        throw new Error('full');
      },
    } as unknown as Storage;
    const persist = localPersist(broken);
    saveSettings(persist, DEFAULT_SETTINGS);
    expect(loadSettings(persist)).toEqual(DEFAULT_SETTINGS);
  });
});

describe('best medals', () => {
  it('are empty when nothing or garbage is stored, and drop unknown tiers', () => {
    expect(loadBest(memoryPersist())).toEqual({});
    expect(loadBest(memoryPersist({ [BEST_KEY]: 'nope' }))).toEqual({});
    expect(loadBest(memoryPersist({ [BEST_KEY]: '{"a":"gold","b":"tin"}' }))).toEqual({ a: 'gold' });
  });

  it('keep a better medal and ignore a worse one', () => {
    const persist = memoryPersist();
    let best = recordMedal(persist, {}, 'river-town', 'silver');
    expect(loadBest(persist)).toEqual({ 'river-town': 'silver' });
    best = recordMedal(persist, best, 'river-town', 'bronze');
    expect(best).toEqual({ 'river-town': 'silver' });
    best = recordMedal(persist, best, 'river-town', 'gold');
    expect(loadBest(persist)).toEqual({ 'river-town': 'gold' });
    const same = recordMedal(persist, best, 'river-town', 'gold');
    expect(same).toBe(best);
  });
});

describe('the tutorial’s progress', () => {
  it('is new until its last card was reached, and stays done', () => {
    const persist = memoryPersist();
    expect(loadTutorialProgress(persist)).toBe('new');
    expect(recordTutorialDone(persist)).toBe('done');
    expect(loadTutorialProgress(persist)).toBe('done');
    expect(loadTutorialProgress(memoryPersist({ [TUTORIAL_KEY]: 'maybe' }))).toBe('new');
  });
});
