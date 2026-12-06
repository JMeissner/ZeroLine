import { describe, expect, it } from 'vitest';
import { rightClicked } from './pointer';

describe('rightClicked', () => {
  it('is a click when the pointer barely moved', () => {
    expect(rightClicked({ x: 100, y: 100 }, { x: 102, y: 101 })).toBe(true);
  });

  it('is a pan when the pointer was dragged', () => {
    expect(rightClicked({ x: 100, y: 100 }, { x: 140, y: 100 })).toBe(false);
  });

  it('is nothing without a press on the battlefield', () => {
    expect(rightClicked(undefined, { x: 100, y: 100 })).toBe(false);
  });
});
