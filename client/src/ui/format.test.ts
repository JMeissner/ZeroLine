import { describe, expect, it } from 'vitest';
import { clockText, countdownText, wavesText } from './format';

describe('the HUD’s text', () => {
  it('writes clocks and countdowns', () => {
    expect(clockText(151)).toBe('02:31');
    expect(clockText(-3)).toBe('00:00');
    expect(countdownText(47.2)).toBe('0:48');
    expect(countdownText(600)).toBe('10:00');
  });

  it('writes the waves', () => {
    expect(wavesText({ arrived: 2, total: 4, nextSeconds: 48 })).toBe('2/4 · next 0:48');
    expect(wavesText({ arrived: 4, total: 4, nextSeconds: undefined })).toBe('4/4');
    expect(wavesText({ arrived: 0, total: 0, nextSeconds: undefined })).toBeUndefined();
  });
});
