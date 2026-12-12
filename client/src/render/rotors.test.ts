import { describe, expect, it } from 'vitest';
import { bladesAt, GROUND_HEIGHT, Heights, rotorsOf } from './rotors';

describe('a helicopter’s rotors', () => {
  it('are one on the gunship, two on the transport turning against each other, none on planes', () => {
    expect(rotorsOf('gunship')).toHaveLength(1);
    expect(rotorsOf('transport').map((r) => r.turn)).toEqual([1, -1]);
    expect(rotorsOf('cargo')).toEqual([]);
  });

  it('sit along its body whichever way it heads, their blades turning', () => {
    const [front] = rotorsOf('transport');
    const south = bladesAt(front!, { x: 10, y: 10 }, Math.PI / 2, 20, 0);
    expect(south.hub.x).toBeCloseTo(10);
    expect(south.hub.y).toBeCloseTo(16);
    expect(south.tips).toHaveLength(3);
    for (const tip of south.tips) expect(Math.hypot(tip.x - south.hub.x, tip.y - south.hub.y)).toBeCloseTo(south.radius);
    expect(bladesAt(front!, { x: 10, y: 10 }, Math.PI / 2, 20, 50).tips).not.toEqual(south.tips);
  });
});

describe('how high an aircraft is drawn', () => {
  it('a transport that stands still sinks to the ground, and goes up again as it leaves', () => {
    const heights = new Heights();
    expect(heights.of('a', 'transport', 3, 16)).toBe(1);
    const sinking = heights.of('a', 'transport', 0, 200);
    expect(sinking).toBeLessThan(1);
    expect(heights.of('a', 'transport', 0, 10_000)).toBeCloseTo(GROUND_HEIGHT);
    expect(heights.of('a', 'transport', 3, 200)).toBeGreaterThan(GROUND_HEIGHT);
  });

  it('a hovering gunship stays up, and one that’s gone is forgotten', () => {
    const heights = new Heights();
    expect(heights.of('g', 'gunship', 0, 10_000)).toBe(1);
    heights.of('a', 'transport', 0, 10_000);
    heights.frame(0, new Set());
    expect(heights.of('a', 'transport', 3, 0)).toBe(1);
  });
});
