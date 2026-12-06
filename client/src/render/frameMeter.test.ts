import { describe, expect, it } from 'vitest';
import { FrameMeter, NO_FRAMES } from './frameMeter';

describe('the frame meter', () => {
  it('reports the means, the worst frame and the slowest layer, then starts over', () => {
    const meter = new FrameMeter();
    meter.frame(10, 2, 1);
    meter.layer('agents', 1.5);
    meter.layer('fog', 0.5);
    meter.frame(30, 4, 3);
    meter.layer('agents', 0.5);
    meter.layer('fog', 2.5);
    const stats = meter.take();
    expect(stats.fps).toBeCloseTo(50);
    expect(stats.frameMs).toBe(20);
    expect(stats.worstMs).toBe(30);
    expect(stats.drawMs).toBe(3);
    expect(stats.renderMs).toBe(2);
    expect(stats.slowest).toEqual({ layer: 'fog', ms: 1.5 });
    expect(meter.take()).toEqual(NO_FRAMES);
  });
});
