import { describe, expect, it } from 'vitest';
import { Side } from '../bridge/snapshot';
import {
  DRONE_SPEED,
  type Drone,
  dronePose,
  FLIGHT_MARGIN_M,
  groundSeen,
  lerp,
  offMapX,
  PLANE_AFTER_MS,
  type Plane,
  planeFraction,
  planePose,
  SHELL_MAX_MS,
  SHELL_MS,
  SHELL_SPEED,
  LIGHT,
  arcApex,
  shellArc,
  shellFall,
  shellFlightMs,
  shellFraction,
  shellStart,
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
    expect(shellFraction(1000, 2000)).toBeCloseTo(0.5);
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

  it("fly in from past the player's left edge and the enemy's right edge", () => {
    const impact = { x: 100, y: 100 };
    const ours = shellStart(impact, Side.Defender, BOUNDS, 50);
    expect(ours).toEqual({ x: -FLIGHT_MARGIN_M, y: 100 });
    expect(shellFall(ours, impact, 50, 0).body.x).toBeLessThan(-FLIGHT_MARGIN_M);
    const theirs = shellStart(impact, Side.Attacker, BOUNDS, 50);
    expect(theirs.y).toBe(100);
    // The shell, drawn up-left of its shadow, starts past the right edge too.
    expect(shellFall(theirs, impact, 50, 0).body.x).toBeCloseTo(BOUNDS.width + FLIGHT_MARGIN_M);
    expect(shellFlightMs(ours, impact)).toBeCloseTo(((100 + FLIGHT_MARGIN_M) / SHELL_SPEED) * 1000);
    expect(shellFlightMs({ x: -5000, y: 100 }, impact)).toBe(SHELL_MAX_MS);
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
    home: { x: offMapX(Side.Defender, BOUNDS), y: 150 },
    startMs: 0,
    arriveMs: 4000,
    endsMs: 24_000,
    state: { phase: 'inbound' },
  };

  it('flies in, circles while its reveal shows, flies home and is gone', () => {
    let d: Drone | undefined = drone;
    expect(dronePose(d, 0).at).toEqual({ x: -FLIGHT_MARGIN_M, y: 150 });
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
    // Back home, past the left edge, then gone.
    const left = d ? dronePose(d, 24_000).at : { x: 0, y: 0 };
    const outMs = (Math.hypot(left.x + FLIGHT_MARGIN_M, left.y - 150) / DRONE_SPEED) * 1000;
    expect(d && stepDrone(d, 24_000 + outMs - 10, 'none')).toBeDefined();
    const gone = d && dronePose(d, 24_000 + outMs).at;
    expect(gone?.x).toBeCloseTo(-FLIGHT_MARGIN_M);
    expect(gone?.y).toBeCloseTo(150);
    expect(d && stepDrone(d, 24_000 + outMs + 1, 'none')).toBeUndefined();
  });

  it("comes from and goes to the enemy's right edge for the enemy", () => {
    const enemy: Drone = { ...drone, side: Side.Attacker, home: { x: offMapX(Side.Attacker, BOUNDS), y: 150 } };
    expect(dronePose(enemy, 0).at).toEqual({ x: BOUNDS.width + FLIGHT_MARGIN_M, y: 150 });
    const d = stepDrone(enemy, 4000, 'none');
    expect(d && dronePose(d, 4000).at.x).toBeCloseTo(224);
  });

  it('leaves from its station and lands back on it', () => {
    const station = { x: 30, y: 250 };
    let d: Drone | undefined = { ...drone, home: station };
    expect(dronePose(d, 0).at).toEqual(station);
    d = stepDrone(d, 4100, 'shown');
    d = d && stepDrone(d, 8000, 'none');
    const left = d ? dronePose(d, 8000).at : station;
    const backMs = (Math.hypot(left.x - station.x, left.y - station.y) / DRONE_SPEED) * 1000;
    const home = d && dronePose(d, 8000 + backMs).at;
    expect(home?.x).toBeCloseTo(station.x);
    expect(home?.y).toBeCloseTo(station.y);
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
});

describe('a shell from its gun', () => {
  const gun = { x: 20, y: 200 };
  const impact = { x: 320, y: 100 };

  it('leaves the gun, rises on its arc and lands on the impact at its tick', () => {
    const apex = arcApex(gun, impact, 1000);
    expect(apex).toBeCloseTo(0.3 * Math.hypot(300, 100));
    expect(shellArc(gun, impact, apex, 0)).toEqual({ shadow: gun, body: gun, lift: 0 });
    const top = shellArc(gun, impact, apex, 0.5);
    expect(top.lift).toBeCloseTo(apex);
    expect(top.shadow).toEqual({ x: 170, y: 150 });
    expect(top.body.x).toBeLessThan(top.shadow.x);
    expect(top.body.y).toBeLessThan(top.shadow.y);
    expect(shellArc(gun, impact, apex, 1)).toEqual({ shadow: impact, body: impact, lift: 0 });
    // Lands when the snapshot says: the fraction reaches 1 at its impact's time.
    expect(shellFraction(0, shellFlightMs(gun, impact))).toBe(1);
  });

  it('rises no higher than its cap', () => {
    expect(arcApex(gun, impact, 40)).toBe(40);
  });
});

describe('the plane from its air entry', () => {
  const plane: Plane = {
    side: Side.Defender,
    from: { x: 200, y: 150 },
    to: { x: 300, y: 150 },
    firstMs: 10_000,
    endMs: 11_500,
    impacts: 16,
    // From (0, 20): it turns in 100 m before the run's start.
    approach: [{ x: 0, y: 20 }, { x: 100, y: 150 }, { x: 200, y: 150 }, { x: 300, y: 150 }],
  };

  it('flies in to its turn, turns in onto the run and drops its first bomb on the line', () => {
    // The line's speed: 100 m over 1.5 s × 16 / 15.
    const speed = 100 / ((1500 * 16) / 15);
    const atStart = 10_000 - 0.5 * (1500 / 15);
    const onRun = planePose(plane, atStart - 50 / speed, BOUNDS);
    expect(onRun?.at.x).toBeCloseTo(150);
    expect(onRun?.at.y).toBeCloseTo(150);
    expect(onRun?.heading).toBeCloseTo(0);
    // Before the turn: on the way from the entry, heading for the turn.
    const before = planePose(plane, atStart - 150 / speed, BOUNDS);
    const toTurn = Math.atan2(130, 100);
    expect(before?.heading).toBeCloseTo(toTurn);
    expect(before?.at.x).toBeCloseTo(100 - 50 * Math.cos(toTurn));
    expect(planePose(plane, atStart, BOUNDS)?.at.x).toBeCloseTo(200);
    // Long before, beyond its entry and the map's margin: not drawn.
    expect(planePose(plane, atStart - 10_000 / speed, BOUNDS)).toBeUndefined();
  });
});

describe("an enemy shell in the fog", () => {
  // A 4 × 2 sight grid of 10 m cells: the viewer sees only cell (1, 0).
  const grid = { width: 4, height: 2, cellSize: 10 };
  const fog = new Uint32Array([1 << 1]);

  it('shows only over ground the viewer sees', () => {
    expect(groundSeen(fog, Side.Defender, grid, { x: 15, y: 5 })).toBe(true);
    expect(groundSeen(fog, Side.Defender, grid, { x: 5, y: 5 })).toBe(false);
    expect(groundSeen(fog, Side.Defender, grid, { x: 15, y: 15 })).toBe(false);
    expect(groundSeen(fog, Side.Defender, grid, { x: -1, y: 5 })).toBe(false);
    expect(groundSeen(new Uint32Array(0), 'all', grid, { x: 5, y: 5 })).toBe(true);
  });
});
