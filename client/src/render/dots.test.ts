import { describe, expect, it } from 'vitest';
import { Side } from '../bridge/snapshot';
import { dotLook, mix } from './dots';
import { SELECTED_TINT, SIDE_TINT } from './palette';

const brightness = (c: number) => ((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff);

describe('dotLook', () => {
  it('draws a steady soldier in his side color at full size', () => {
    expect(dotLook(Side.Defender, 'steady', false)).toEqual({ tint: SIDE_TINT[0], scale: 1 });
    expect(dotLook(Side.Attacker, 'steady', true)).toEqual({ tint: SELECTED_TINT[1], scale: 1 });
  });

  it('dims the suppressed, darkens and shrinks the pinned, and washes the routing out', () => {
    const steady = brightness(SIDE_TINT[1]);
    const suppressed = dotLook(Side.Attacker, 'suppressed', false);
    const pinned = dotLook(Side.Attacker, 'pinned', false);
    const routing = dotLook(Side.Attacker, 'routing', false);
    expect(brightness(suppressed.tint)).toBeLessThan(steady);
    expect(brightness(pinned.tint)).toBeLessThan(brightness(suppressed.tint));
    expect(pinned.scale).toBe(0.75);
    expect(brightness(routing.tint)).toBeGreaterThan(steady);
    expect(routing.scale).toBe(1);
  });
});

describe('mix', () => {
  it('moves each channel toward the other color', () => {
    expect(mix(0x000000, 0xffffff, 0.5)).toBe(0x808080);
    expect(mix(0xff0000, 0x0000ff, 0)).toBe(0xff0000);
    expect(mix(0xff0000, 0x0000ff, 1)).toBe(0x0000ff);
  });
});
