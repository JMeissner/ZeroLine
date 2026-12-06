import { describe, expect, it } from 'vitest';
import { NO_FRAME_VIEW } from '../../state/store';
import { frameLevel, frameMeterLines } from './FrameMeter';

describe('the frame meter text', () => {
  it('splits the frame into draw, render and the rest, and adds the sim once running', () => {
    const frame = { fps: 41.6, frameMs: 24.04, worstMs: 61.2, drawMs: 6.1, renderMs: 3.2, slowest: { layer: 'agents', ms: 2.44 }, ticksPerSecond: 19.8 };
    expect(frameMeterLines(frame, 7.25)).toEqual([
      '42 fps · 24.0 ms · worst 61.2',
      'draw 6.1 · render 3.2 · rest 14.7',
      'slowest agents 2.4',
      'sim 19.8 t/s · step 7.3',
    ]);
    expect(frameMeterLines(NO_FRAME_VIEW, undefined)).toEqual(['0 fps · 0.0 ms · worst 0.0', 'draw 0.0 · render 0.0 · rest 0.0']);
  });

  it('grades the frame rate', () => {
    expect(frameLevel(60)).toBe('good');
    expect(frameLevel(35)).toBe('fair');
    expect(frameLevel(12)).toBe('poor');
  });
});
