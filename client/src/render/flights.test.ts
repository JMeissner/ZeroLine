import { describe, expect, it } from 'vitest';
import { Side } from '../bridge/snapshot';
import {
  clampToMap,
  DRONE_OUT_MS,
  type Drone,
  dronePose,
  lerp,
  PLANE_AFTER_MS,
  type Plane,
  planeFraction,
  planePose,
  SHELL_MS,
  LIGHT,
  shellFall,
  shellFraction,
  shellOrigin,
  stepDrone,
} from './flights';

const BOUNDS = { width: 400, height: 300 };

describe('shells', () => {
  it('slide along their track over the last SHELL_MS, landing on the point', () => {
    expect(shellFraction(SHELL_MS + 1)).toBeUndefined();
    expect(shellFraction(SHELL_MS)).toBe(0);
    expect(shellFraction(SHELL_MS / 4)).toBeCloseTo(0.75);
    expect(shellFraction(0)).toBe(1);
    expect(shellFraction(-1)).toBeUndefined();
    const impact = { x: 100, y: 100 };
    const origin = shellOrigin(impact, { x: 100, y: 0 }, 30);
    expect(origin).toEqual({ x: 100, y: 70 });
    expect(lerp(origin, impact, shellFraction(SHELL_MS / 2) ?? 0)).toEqual({ x: 100, y: 85 });
  });

  it('come down from high above their shadow onto the point', () => {
    const impact = { x: 100, y: 100 };
    const high = shellFall({ x: 90, y: 100 }, impact, 50, 0);
    expect(high.shadow).toEqual({ x: 90, y: 100 });
    expect(high.lift).toBe(50);
    // Drawn toward the light from its shadow: up and to the left.
    expect(high.body.x).toBeCloseTo(90 - LIGHT.x * 50);
    expect(high.body.y).toBeCloseTo(100 - LIGHT.y * 50);
    expect(high.body.y).toBeLessThan(70);
    const half = shellFall({ x: 90, y: 100 }, impact, 50, 0.5);
    expect(half.shadow).toEqual({ x: 95, y: 100 });
    expect(half.lift).toBe(25);
    const landed = shellFall({ x: 90, y: 100 }, impact, 50, 1);
    expect(landed).toEqual({ shadow: impact, body: impact, lift: 0 });
  });

  it('come straight down when cast from home', () => {
    expect(shellOrigin({ x: 5, y: 5 }, { x: 5, y: 5 }, 30)).toEqual({ x: 5, y: 5 });
  });
});

describe('the plane', () => {
  // 16 bombs 2 ticks (100 ms) apart along a 160 m line, as the air strike drops them.
  const plane: Plane = { side: Side.Defender, from: { x: 100, y: 150 }, to: { x: 260, y: 150 }, firstMs: 10_000, endMs: 11_500, impacts: 16 };

  it('is over bomb i at its tick', () => {
    for (const i of [0, 5, 15]) {
      const bomb = lerp(plane.from, plane.to, (i + 0.5) / 16);
      const pose = planePose(plane, plane.firstMs + i * 100, BOUNDS);
      expect(pose?.at.x).toBeCloseTo(bomb.x);
      expect(pose?.at.y).toBeCloseTo(bomb.y);
      expect(pose?.heading).toBeCloseTo(0);
    }
  });

  it('comes in over the map edge and is gone past the other or after a while', () => {
    // 150 m per 1.5 s: 100 m/s. 100 m before the line it's at the edge.
    expect(planeFraction(plane, plane.firstMs - 1000)).toBeLessThan(0);
    expect(planePose(plane, plane.firstMs - 2000, BOUNDS)).toBeUndefined();
    expect(planePose(plane, plane.firstMs - 1000, BOUNDS)).toBeDefined();
    expect(planePose(plane, plane.endMs + 1000, BOUNDS)).toBeDefined();
    expect(planePose(plane, plane.endMs + 2000, BOUNDS)).toBeUndefined();
    const slow = { ...plane, endMs: plane.firstMs + 60_000 };
    expect(planePose(slow, slow.endMs + PLANE_AFTER_MS + 1, BOUNDS)).toBeUndefined();
  });
});

describe('the drone', () => {
  const drone: Drone = {
    side: Side.Defender,
    center: { x: 200, y: 150 },
    radius: 60,
    entry: { x: 0, y: 150 },
    home: { x: 0, y: 150 },
    startMs: 0,
    arriveMs: 4000,
    endsMs: 24_000,
    state: { phase: 'inbound' },
  };

  it('flies in, circles while its reveal shows, flies home and is gone', () => {
    let d: Drone | undefined = drone;
    const mid = dronePose(d, 2000).at;
    expect(mid.x).toBeGreaterThan(0);
    expect(mid.x).toBeLessThan(200);
    d = stepDrone(d, 4000, 'none');
    expect(d?.state).toEqual({ phase: 'orbit', reveal: 'awaited' });
    // It joins the orbit on the side it came from, at 0.4 × the radius.
    expect(d && dronePose(d, 4000).at.x).toBeCloseTo(176);
    d = d && stepDrone(d, 4050, 'shown');
    expect(d?.state).toEqual({ phase: 'orbit', reveal: 'seen' });
    d = d && stepDrone(d, 10_000, 'shown');
    const r = d && Math.hypot(dronePose(d, 10_000).at.x - 200, dronePose(d, 10_000).at.y - 150);
    expect(r).toBeCloseTo(24);
    d = d && stepDrone(d, 24_000, 'shown');
    expect(d?.state).toEqual({ phase: 'outbound', since: 24_000 });
    expect(d && dronePose(d, 25_000).at.x).toBeLessThan(d ? dronePose(d, 24_000).at.x : 0);
    expect(d && stepDrone(d, 24_000 + DRONE_OUT_MS, 'none')).toBeUndefined();
  });

  it('flies home when the reveal ends early', () => {
    let d = stepDrone(drone, 4100, 'shown');
    d = d && stepDrone(d, 8000, 'none');
    expect(d?.state).toEqual({ phase: 'outbound', since: 8000 });
  });

  it('circles an enemy reveal it can’t see for the reveal’s time', () => {
    let d = stepDrone(drone, 4100, 'none');
    d = d && stepDrone(d, 20_000, 'none');
    expect(d?.state.phase).toBe('orbit');
    d = d && stepDrone(d, 24_000, 'none');
    expect(d?.state.phase).toBe('outbound');
  });

  it('starts at its home, or where the way there leaves the map', () => {
    expect(clampToMap({ x: 200, y: 150 }, { x: 50, y: 20 }, BOUNDS)).toEqual({ x: 50, y: 20 });
    expect(clampToMap({ x: 200, y: 150 }, { x: -200, y: 150 }, BOUNDS)).toEqual({ x: 0, y: 150 });
    const corner = clampToMap({ x: 200, y: 150 }, { x: 600, y: 450 }, BOUNDS);
    expect(corner.x).toBeCloseTo(400);
    expect(corner.y).toBeCloseTo(300);
  });
});
