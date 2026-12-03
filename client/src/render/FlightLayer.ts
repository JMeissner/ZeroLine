import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import type { Catalog, MissionSetup, Vec2 } from '../bridge/protocol';
import { Side, type Snapshot, type StrikeView } from '../bridge/snapshot';
import {
  type Bounds,
  clampToMap,
  type Drone,
  dronePose,
  lerp,
  type Plane,
  planeFraction,
  planePose,
  type Pose,
  LIGHT,
  SHELL_FALL_PX,
  SHELL_HIGH_SCALE,
  SHELL_MS,
  SHELL_RUN_PX,
  shellFall,
  shellFraction,
  shellOrigin,
  stepDrone,
} from './flights';
import type { Frame, FrameTime, Layer } from './Layer';
import {
  AIRCRAFT,
  AIRCRAFT_SHADOW,
  AIRCRAFT_SHADOW_ALPHA,
  AIRCRAFT_SHADOW_PX,
  DRONE_PX,
  PLANE_PX,
  SHELL,
  SHELL_PX,
  SHELL_STREAK,
  SIDE_TINT,
} from './palette';

/** Each side's rear: where its shells, planes and drones come from. */
export type Homes = MissionSetup['home'];

/** Textures are drawn this many times sharper than their screen size. */
const RESOLUTION = 3;
/** The simulation's fixed rate: the catalog's times are in seconds. */
const TICKS_PER_SECOND = 20;
/** How high a plane flies above its shadow, screen px: its bombs fall from there. */
const PLANE_HEIGHT_PX = Math.hypot(AIRCRAFT_SHADOW_PX.x, AIRCRAFT_SHADOW_PX.y);
/** A reveal belongs to a drone whose point is this close, m. */
const SAME_POINT_M = 0.5;

/**
 * What comes down and flies over (plan M11.3d, Decision 9; the timing in `flights.ts`):
 * shells and bombs onto their impacts in the snapshot's `incoming`, drawn under the blasts
 * (`shells`, a layer of its own beside the strikes); each air strike's plane and each recon
 * drone over everything else, fog included, with a shadow. Planes and drones are tracked
 * across frames (they outlive their strike). The same size on screen at every zoom.
 * `drawn` counts what's in the air (the canvas's `data-flights`).
 */
export class FlightLayer implements Layer {
  readonly container = new Container();
  /** The shells' layer: drawn by this one's update, placed beside the strikes. */
  readonly shells: Layer;
  /** How many shells, planes and drones the last frame drew. */
  drawn = 0;
  private readonly shellLines = new Graphics();
  private readonly sprites: Sprite[] = [];
  private readonly textures = new Map<string, Texture>();
  private readonly planes = new Map<string, Plane>();
  private readonly drones = new Map<string, Drone>();
  private bounds: Bounds;

  constructor(
    private readonly renderer: Renderer,
    private readonly catalog: Catalog,
    bounds: Bounds,
    private homes: Homes | undefined,
  ) {
    this.bounds = bounds;
    const shells = new Container();
    shells.addChild(this.shellLines);
    this.shells = { container: shells, update: () => {}, destroy: () => {} };
  }

  /** Where each side's shells, planes and drones come from (the mission's homes). */
  setHomes(homes: Homes): void {
    this.homes = homes;
  }

  update({ snapshot, camera, time }: Frame): void {
    const px = 1 / camera.zoom;
    if (snapshot) this.track(snapshot, time);
    const shells = snapshot ? this.drawShells(snapshot, time, px) : 0;
    let n = 0;
    for (const plane of this.planes.values()) {
      const pose = planePose(plane, time.nowMs, this.bounds);
      if (pose) n = this.aircraft(n, pose, `plane:${plane.side}`, px);
    }
    for (const drone of this.drones.values()) n = this.aircraft(n, dronePose(drone, time.nowMs), `drone:${drone.side}`, px);
    this.sprites.forEach((s, i) => (s.visible = i < n));
    this.drawn = shells + n / 2;
  }

  destroy(): void {
    this.shells.container.destroy({ children: true });
    this.container.destroy({ children: true });
    for (const t of this.textures.values()) t.destroy(true);
  }

  /** Starts a plane or drone for each new strike, keeps them up to date, and lets go of
   * the ones that are gone. */
  private track(snapshot: Snapshot, time: FrameTime): void {
    const { nowMs, snapshotMs, tickMs } = time;
    for (const s of snapshot.strikes) {
      const ability = this.catalog.abilities[s.def];
      if (ability?.look === 'bombs') {
        const key = strikeKey(s);
        const known = this.planes.get(key);
        // `firstInTicks` stops at 0 once the bombs fall: the plane keeps the time it had.
        const firstMs = s.firstInTicks > 0 || !known ? snapshotMs + s.firstInTicks * tickMs : known.firstMs;
        this.planes.set(key, { side: s.side, from: s.from, to: s.to, firstMs, endMs: snapshotMs + s.endInTicks * tickMs, impacts: ability.impacts });
      } else if (ability?.look === 'drone' && ability.target.kind === 'area') {
        const key = `${s.side}:${s.from.x},${s.from.y}`;
        if (this.drones.has(key)) continue;
        const home = this.home(s.side) ?? s.from;
        const arriveMs = snapshotMs + s.firstInTicks * tickMs;
        this.drones.set(key, {
          side: s.side,
          center: s.from,
          radius: ability.target.radius,
          entry: clampToMap(s.from, home, this.bounds),
          home,
          startMs: nowMs,
          arriveMs,
          endsMs: arriveMs + ability.revealSeconds * TICKS_PER_SECOND * tickMs,
          state: { phase: 'inbound' },
        });
      }
    }
    for (const [key, plane] of this.planes) {
      if (nowMs > plane.endMs && !planePose(plane, nowMs, this.bounds)) this.planes.delete(key);
    }
    for (const [key, drone] of this.drones) {
      const shown = snapshot.effects.some((e) => e.side === drone.side && near(e.at, drone.center));
      const next = stepDrone(drone, nowMs, shown ? 'shown' : 'none');
      if (next) this.drones.set(key, next);
      else this.drones.delete(key);
    }
  }

  /** Each shell or bomb in its last `SHELL_MS`: its shadow running onto its point and
   * darkening, and the shell coming down onto it from high up with its streak behind
   * (`shellFall`). How many were drawn. */
  private drawShells(snapshot: Snapshot, time: FrameTime, px: number): number {
    const g = this.shellLines.clear();
    let n = 0;
    for (const impact of snapshot.incoming) {
      const strike = snapshot.strikes[impact.strike];
      const look = strike && this.catalog.abilities[strike.def]?.look;
      if (!strike || (look !== 'shells' && look !== 'bombs')) continue;
      const landMs = time.snapshotMs + impact.inTicks * time.tickMs;
      const fraction = shellFraction(landMs - time.nowMs);
      if (fraction === undefined) continue;
      // A bomb leaves the plane (its shadow under the plane's); a shell comes in steeply
      // from the caster's side.
      const [groundFrom, height] =
        look === 'bombs'
          ? [this.bombRelease(strike, landMs, px), PLANE_HEIGHT_PX * px]
          : [shellOrigin(impact.at, this.home(strike.side) ?? impact.at, SHELL_RUN_PX * px), SHELL_FALL_PX * px];
      const fall = shellFall(groundFrom, impact.at, height, fraction);
      g.circle(fall.shadow.x, fall.shadow.y, SHELL_PX.shadow * (0.4 + 0.6 * fraction) * px).fill({
        color: AIRCRAFT_SHADOW,
        alpha: AIRCRAFT_SHADOW_ALPHA * (0.3 + 0.7 * fraction),
      });
      // It moves in a straight line from where it showed onto the impact.
      const start = shellFall(groundFrom, impact.at, height, 0).body;
      const d = Math.hypot(impact.at.x - start.x, impact.at.y - start.y);
      const dir = d > 1e-6 ? { x: (impact.at.x - start.x) / d, y: (impact.at.y - start.y) / d } : { x: LIGHT.x, y: LIGHT.y };
      const size = px * (1 + (SHELL_HIGH_SCALE * fall.lift) / Math.max(height, 1e-6));
      const at = fall.body;
      const tail = Math.min(SHELL_PX.streak * size, d * fraction);
      g.moveTo(at.x - dir.x * tail, at.y - dir.y * tail)
        .lineTo(at.x, at.y)
        .stroke({ width: SHELL_PX.width * 0.75 * size, color: SHELL_STREAK, alpha: 0.7 });
      const [l, w] = [(SHELL_PX.length / 2) * size, (SHELL_PX.width / 2) * size];
      g.poly([
        at.x + dir.x * l - dir.y * w,
        at.y + dir.y * l + dir.x * w,
        at.x + dir.x * l + dir.y * w,
        at.y + dir.y * l - dir.x * w,
        at.x - dir.x * l + dir.y * w,
        at.y - dir.y * l - dir.x * w,
        at.x - dir.x * l - dir.y * w,
        at.y - dir.y * l + dir.x * w,
      ]).fill(SHELL);
      n++;
    }
    return n;
  }

  /** Where a bomb landing at `landMs` left its plane, on the ground: under the plane
   * `SHELL_MS` before, where its shadow is drawn. */
  private bombRelease(strike: StrikeView, landMs: number, px: number): Vec2 {
    const plane = this.planes.get(strikeKey(strike));
    const at = plane ? lerp(plane.from, plane.to, planeFraction(plane, landMs - SHELL_MS)) : strike.from;
    return { x: at.x + AIRCRAFT_SHADOW_PX.x * px, y: at.y + AIRCRAFT_SHADOW_PX.y * px };
  }

  /** A plane or drone and its shadow, as sprites `n` and `n + 1`; the next free one. */
  private aircraft(n: number, pose: Pose, key: string, px: number): number {
    const texture = this.texture(key);
    const shadow = this.sprite(n);
    shadow.texture = texture;
    shadow.tint = AIRCRAFT_SHADOW;
    shadow.alpha = AIRCRAFT_SHADOW_ALPHA;
    shadow.position.set(pose.at.x + AIRCRAFT_SHADOW_PX.x * px, pose.at.y + AIRCRAFT_SHADOW_PX.y * px);
    const body = this.sprite(n + 1);
    body.texture = texture;
    body.position.set(pose.at.x, pose.at.y);
    for (const s of [shadow, body]) {
      s.rotation = pose.heading;
      s.scale.set(px);
    }
    return n + 2;
  }

  private sprite(i: number): Sprite {
    let sprite = this.sprites[i];
    if (!sprite) {
      sprite = new Sprite({ anchor: 0.5 });
      this.sprites.push(sprite);
      this.container.addChild(sprite);
    }
    return sprite;
  }

  private home(side: Side): Vec2 | undefined {
    return side === Side.Defender ? this.homes?.defender : this.homes?.attacker;
  }

  /** A plane's or a drone's silhouette, nose to +x, with its side's marks, drawn once. */
  private texture(key: string): Texture {
    const cached = this.textures.get(key);
    if (cached) return cached;
    const [kind, sideText] = key.split(':');
    const mark = SIDE_TINT[sideText === '1' ? 1 : 0];
    const size = kind === 'plane' ? PLANE_PX : DRONE_PX;
    const g = new Graphics();
    // Drawn in a 36 × 36 (plane) or 22 × 22 (drone) box, scaled to its size.
    if (kind === 'plane') {
      g.scaleTransform(size / 36, size / 36);
      g.roundRect(2, 16.3, 33, 3.4, 1.7).fill(AIRCRAFT);
      g.poly([21, 16, 12, 2.5, 8.5, 2.5, 12, 16, 12, 20, 8.5, 33.5, 12, 33.5, 21, 20]).fill(AIRCRAFT);
      g.poly([7, 17, 3, 10.5, 1, 10.5, 2.5, 17, 2.5, 19, 1, 25.5, 3, 25.5, 7, 19]).fill(AIRCRAFT);
      g.circle(12.5, 7, 1.6).fill(mark).circle(12.5, 29, 1.6).fill(mark);
    } else {
      g.scaleTransform(size / 22, size / 22);
      g.roundRect(3, 10, 17, 2, 1).fill(AIRCRAFT);
      g.roundRect(10.5, 1, 2.6, 20, 1).fill(AIRCRAFT);
      g.moveTo(4.5, 11).lineTo(1, 6.5).moveTo(4.5, 11).lineTo(1, 15.5).stroke({ width: 1.4, color: AIRCRAFT });
      g.circle(11.8, 4, 1).fill(mark).circle(11.8, 18, 1).fill(mark);
    }
    const texture = this.renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, size, size), resolution: RESOLUTION, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }
}

function strikeKey(s: StrikeView): string {
  return `${s.side}:${s.def}:${s.from.x},${s.from.y}:${s.to.x},${s.to.y}`;
}

function near(a: Vec2, b: Vec2): boolean {
  return Math.abs(a.x - b.x) <= SAME_POINT_M && Math.abs(a.y - b.y) <= SAME_POINT_M;
}
