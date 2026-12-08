import { describe, expect, it } from 'vitest';
import { planePath } from '../bridge/planePath';
import { Side } from '../bridge/snapshot';
import {
  approachDistance,
  ARC_SHADOW,
  DRONE_LAP_MS,
  DRONE_ORBIT,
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
  const r = 60 * DRONE_ORBIT;
  const fromCenter = (p: { x: number; y: number }) => Math.hypot(p.x - 200, p.y - 150);
  /** The smallest turn between two headings, rad. */
  const turn = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));

  it('flies in straight onto its circle along a tangent, without turning at the join', () => {
    expect(dronePose(drone, 0).at).toEqual({ x: -FLIGHT_MARGIN_M, y: 150 });
    const mid = dronePose(drone, 2000).at;
    expect(mid.x).toBeGreaterThan(0);
    expect(mid.x).toBeLessThan(200);
    const inbound = dronePose(drone, 3999);
    const d = stepDrone(drone, 4000, 'none');
    expect(d?.state).toEqual({ phase: 'orbit', reveal: 'awaited' });
    const joined = d && dronePose(d, 4000);
    expect(joined && fromCenter(joined.at)).toBeCloseTo(r);
    expect(joined && turn(joined.heading, inbound.heading)).toBeLessThan(0.01);
    expect(joined && Math.hypot(joined.at.x - inbound.at.x, joined.at.y - inbound.at.y)).toBeLessThan(1);
  });

  it('circles while its reveal shows, then leaves along a tangent home and is gone', () => {
    let d: Drone | undefined = stepDrone(drone, 4000, 'none');
    d = d && stepDrone(d, 4050, 'shown');
    expect(d?.state).toEqual({ phase: 'orbit', reveal: 'seen' });
    d = d && stepDrone(d, 10_000, 'shown');
    expect(d && fromCenter(dronePose(d, 10_000).at)).toBeCloseTo(r);
    d = d && stepDrone(d, 24_000, 'shown');
    expect(d?.state).toEqual({ phase: 'outbound', since: 24_000 });
    // It goes on round its circle, never jumping or snapping round, and heads home.
    let last = d && dronePose(d, 24_000);
    let leftAt: number | undefined;
    for (let t = 24_000; d && last && t <= 24_000 + DRONE_LAP_MS + 30_000; t += 20) {
      const pose = dronePose(d, t);
      expect(Math.hypot(pose.at.x - last.at.x, pose.at.y - last.at.y)).toBeLessThan(2);
      expect(turn(pose.heading, last.heading)).toBeLessThan(0.1);
      if (leftAt === undefined && fromCenter(pose.at) > r + 0.5) leftAt = t;
      last = pose;
      if (!stepDrone(d, t, 'none')) break;
    }
    expect(leftAt).toBeDefined();
    expect(leftAt).toBeLessThanOrEqual(24_000 + DRONE_LAP_MS);
    // Home, past the left edge, then gone.
    expect(last?.at.x).toBeCloseTo(-FLIGHT_MARGIN_M);
    expect(last?.at.y).toBeCloseTo(150);
    const gone = d && last ? 24_000 + DRONE_LAP_MS + 30_000 : 0;
    expect(d && stepDrone(d, gone, 'none')).toBeUndefined();
  });

  it("comes from and goes to the enemy's right edge for the enemy", () => {
    const enemy: Drone = { ...drone, side: Side.Attacker, home: { x: offMapX(Side.Attacker, BOUNDS), y: 150 } };
    expect(dronePose(enemy, 0).at).toEqual({ x: BOUNDS.width + FLIGHT_MARGIN_M, y: 150 });
    const d = stepDrone(enemy, 4000, 'none');
    // It joins on the side it came from.
    expect(d && dronePose(d, 4000).at.x).toBeGreaterThan(200);
  });

  it('leaves from its station and lands back on it', () => {
    const station = { x: 30, y: 250 };
    let d: Drone | undefined = { ...drone, home: station };
    expect(dronePose(d, 0).at).toEqual(station);
    d = stepDrone(d, 4100, 'shown');
    d = d && stepDrone(d, 8000, 'none');
    const home = d && dronePose(d, 8000 + DRONE_LAP_MS + (Math.hypot(200 - 30, 150 - 250) / DRONE_SPEED) * 1000).at;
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

  it('flies straight from the gun onto the impact, its shadow showing how high it is', () => {
    const apex = arcApex(gun, impact, 1000);
    expect(apex).toBeCloseTo(0.3 * Math.hypot(300, 100));
    expect(shellArc(gun, impact, apex, 0)).toEqual({ shadow: gun, body: gun, lift: 0 });
    // Seen from above, always on the line from the gun to the impact: it never curves.
    for (const f of [0.1, 0.3, 0.5, 0.8]) {
      const { body } = shellArc(gun, impact, apex, f);
      const cross = (body.x - gun.x) * (impact.y - gun.y) - (body.y - gun.y) * (impact.x - gun.x);
      expect(cross).toBeCloseTo(0);
    }
    const top = shellArc(gun, impact, apex, 0.5);
    expect(top.lift).toBeCloseTo(apex);
    expect(top.body).toEqual({ x: 170, y: 150 });
    // Its shadow falls away from the light, farther the higher it is.
    expect(top.shadow.x - top.body.x).toBeCloseTo(LIGHT.x * apex * ARC_SHADOW);
    expect(top.shadow.y - top.body.y).toBeCloseTo(LIGHT.y * apex * ARC_SHADOW);
    expect(shellArc(gun, impact, apex, 1)).toEqual({ shadow: impact, body: impact, lift: 0 });
    // Lands when the snapshot says: the fraction reaches 1 at its impact's time.
    expect(shellFraction(0, shellFlightMs(gun, impact))).toBe(1);
  });

  it('rises no higher than its cap', () => {
    expect(arcApex(gun, impact, 40)).toBe(40);
  });
});

describe('the plane from its air entry', () => {
  // A run east from (200, 150); the entry off to the south-west. 16 bombs over 1.5 s.
  const from = { x: 200, y: 150 };
  const to = { x: 300, y: 150 };
  const entry = { x: 0, y: 290 };
  const path = planePath(entry, from, to, 60);
  const plane: Plane = { side: Side.Defender, from, to, firstMs: 10_000, endMs: 11_500, impacts: 16, approach: { path, castMs: 5_000 } };
  const turn = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
  // When it's at the run's start, and its speed there (m per ms).
  const atStart = 10_000 - 0.5 * (1500 / 15);
  const lineSpeed = 100 / ((1500 * 16) / 15);

  it('is at its air entry when it is called in', () => {
    const pose = planePose(plane, 5_000, BOUNDS);
    expect(pose?.at.x).toBeCloseTo(entry.x);
    expect(pose?.at.y).toBeCloseTo(entry.y);
  });

  it('turns onto its run smoothly, never jumping or snapping round', () => {
    let last = planePose(plane, 5_000, BOUNDS);
    let turned = 0;
    for (let t = 5_000; t <= 11_000; t += 10) {
      const pose = planePose(plane, t, BOUNDS);
      expect(pose).toBeDefined();
      if (!pose || !last) continue;
      expect(Math.hypot(pose.at.x - last.at.x, pose.at.y - last.at.y)).toBeLessThan(3);
      expect(turn(pose.heading, last.heading)).toBeLessThan(0.08);
      turned += turn(pose.heading, last.heading);
      last = pose;
    }
    // It did turn: from heading north-east onto east.
    expect(turned).toBeGreaterThan(0.5);
  });

  it('reaches the run lined up, at the run’s speed, and drops its first bomb on the line', () => {
    const lined = planePose(plane, atStart - 30 / lineSpeed, BOUNDS);
    expect(lined?.at.y).toBeCloseTo(150);
    expect(lined?.heading).toBeCloseTo(0);
    expect(planePose(plane, atStart, BOUNDS)?.at.x).toBeCloseTo(200);
    const a = planePose(plane, atStart - 20, BOUNDS);
    const b = planePose(plane, atStart, BOUNDS);
    expect(a && b && (b.at.x - a.at.x) / 20).toBeCloseTo(lineSpeed, 2);
  });

  it('slows evenly over its way in, from still if it must', () => {
    expect(approachDistance(0, 1000, 500, 0.3)).toBe(0);
    expect(approachDistance(1000, 1000, 500, 0.3)).toBeCloseTo(500);
    expect(approachDistance(2000, 1000, 500, 0.3)).toBeCloseTo(500);
    // Its speed at the end is the line's.
    expect(approachDistance(1000, 1000, 500, 0.3) - approachDistance(999, 1000, 500, 0.3)).toBeCloseTo(0.3, 2);
    // Too short a way to fly at the line's speed: it starts from still.
    expect(approachDistance(500, 1000, 100, 0.5)).toBeCloseTo(25);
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
