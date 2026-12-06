import { describe, expect, it } from 'vitest';
import { place } from './space';
import { testBank } from './testBank';

const { space } = testBank();
/** 100 m across, centered on (50, 50): the near view. */
const VIEW = { x: 0, y: 0, width: 100, height: 100 };

describe('a sound in the world', () => {
  it('is full and centered in the middle of the screen', () => {
    expect(place({ x: 50, y: 50 }, VIEW, space)).toEqual({ gain: 1, pan: 0, cutoffHz: 20000 });
  });

  it('pans with its place across the screen and is quieter at the edge', () => {
    const right = place({ x: 100, y: 50 }, VIEW, space);
    expect(right.pan).toBeCloseTo(1);
    expect(right.gain).toBeCloseTo(0.7);
    expect(place({ x: 25, y: 50 }, VIEW, space).pan).toBeCloseTo(-0.5);
  });

  it('fades offscreen and muffles, but stays faintly audible', () => {
    const near = place({ x: 150, y: 50 }, VIEW, space);
    const far = place({ x: 5000, y: 50 }, VIEW, space);
    expect(near.gain).toBeLessThan(0.7);
    expect(near.cutoffHz).toBeLessThan(20000);
    expect(far.gain).toBe(0.05);
    expect(far.cutoffHz).toBeCloseTo(800);
  });

  it('is quieter and duller with the camera zoomed out', () => {
    const wide = { x: -450, y: -450, width: 1000, height: 1000 };
    const p = place({ x: 50, y: 50 }, wide, space);
    expect(p.gain).toBeCloseTo(0.5);
    expect(p.cutoffHz).toBeLessThan(5000);
  });

  it('is flat without a camera', () => {
    expect(place({ x: 5000, y: 50 }, undefined, space)).toEqual({ gain: 1, pan: 0, cutoffHz: 20000 });
  });
});
