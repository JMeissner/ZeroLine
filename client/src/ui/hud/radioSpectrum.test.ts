import { describe, expect, it } from 'vitest';
import { BARS, BURST_MS, envelope, live, NET_BAR, spectrum } from './radioSpectrum';

const steady = () => 1;

describe('the radio spectrum', () => {
  it('is grey static, low on every bar, when nothing comes in', () => {
    const bars = spectrum([], 0, Math.random);
    expect(bars).toHaveLength(BARS);
    expect(bars.every((b) => b.net === 'none' && b.level > 0 && b.level < 0.2)).toBe(true);
  });

  it("bursts on the line's net: blue for the own net, red for the hostile one", () => {
    const own = spectrum([{ net: 'own', start: 0 }], 500, steady);
    expect(own[NET_BAR.own]?.net).toBe('own');
    expect(own[NET_BAR.own]?.level).toBeGreaterThan(0.6);
    expect(own[NET_BAR.hostile]?.net).toBe('none');
    const hostile = spectrum([{ net: 'hostile', start: 0 }], 500, steady);
    expect(hostile[NET_BAR.hostile]?.net).toBe('hostile');
    expect(hostile[NET_BAR.own]?.net).toBe('none');
  });

  it('rises, carries and fades back to static', () => {
    expect(envelope(-1)).toBe(0);
    expect(envelope(60)).toBeCloseTo(0.5);
    expect(envelope(1000)).toBe(1);
    expect(envelope(2400)).toBeGreaterThan(0);
    expect(envelope(2400)).toBeLessThan(1);
    expect(envelope(BURST_MS)).toBe(0);
    const burst = { net: 'hostile' as const, start: 0 };
    expect(live([burst], BURST_MS - 1)).toEqual([burst]);
    expect(live([burst], BURST_MS)).toEqual([]);
    expect(spectrum([burst], BURST_MS, steady).every((b) => b.net === 'none')).toBe(true);
  });
});
