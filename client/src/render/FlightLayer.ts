import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import { planePath } from '../bridge/planePath';
import type { Catalog, Vec2 } from '../bridge/protocol';
import type { Snapshot, StrikeView } from '../bridge/snapshot';
import {
  arcApex,
  type Bounds,
  type Drone,
  dronePose,
  groundSeen,
  lerp,
  offMapX,
  type Plane,
  planeFraction,
  planePose,
  type Pose,
  LIGHT,
  SHELL_FALL_PX,
  SHELL_HIGH_SCALE,
  SHELL_MS,
  shellArc,
  shellFall,
  shellFlightMs,
  shellFraction,
  shellStart,
  stepDrone,
} from './flights';
import type { Frame, FrameTime, Layer } from './Layer';
import {
  AIRCRAFT,
  AIRCRAFT_SHADOW,
  AIRCRAFT_SHADOW_ALPHA,
  AIRCRAFT_SHADOW_PX,
  BULLET_FLASH,
  DRONE_PX,
  PLANE_PX,
  SHELL,
  SHELL_PX,
  SHELL_STREAK,
  SIDE_TINT,
} from './palette';

/** Textures are drawn this many times sharper than their screen size. */
const RESOLUTION = 3;
/** The simulation's fixed rate: the catalog's times are in seconds. */
const TICKS_PER_SECOND = 20;
/** How high a plane flies above its shadow, screen px: its bombs fall from there. */
const PLANE_HEIGHT_PX = Math.hypot(AIRCRAFT_SHADOW_PX.x, AIRCRAFT_SHADOW_PX.y);
/** A reveal belongs to a drone whose point is this close, m. */
const SAME_POINT_M = 0.5;
/** A gun's muzzle flash: how long, ms, and how big, screen px. */
const MUZZLE_MS = 220;
const MUZZLE_PX = 9;

/**
 * What comes down and flies over (plan M11.3d, Decision 9; plan M15, Decision 10; the
 * timing in `flights.ts`): shells and bombs onto their impacts in the snapshot's
 * `incoming`, drawn under the blasts (`shells`, a layer of its own beside the strikes): a
 * shell on its arc from its gun (an enemy's only over ground the viewer sees, so it comes
 * out of the fog and its gun stays hidden; the viewer's own gun flashes as it fires), one
 * from overhead in from its side's edge; each air strike's plane, in from its air entry, and
 * each recon drone, out from its station, over everything else, fog included, with a shadow.
 * Planes and drones are tracked across frames (they outlive their strike). The same size on
 * screen at every zoom. `drawn` counts what's in the air (the canvas's `data-flights`).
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
  /** The strikes seen so far (their keys), and the viewer's guns flashing: where, since. */
  private readonly seen = new Set<string>();
  private flashes: { at: Vec2; sinceMs: number }[] = [];
  constructor(
    private readonly renderer: Renderer,
    private readonly catalog: Catalog,
    private readonly bounds: Bounds,
  ) {
    const shells = new Container();
    shells.addChild(this.shellLines);
    this.shells = { container: shells, update: () => {}, destroy: () => {} };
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
    const keys = new Set<string>();
    for (const s of snapshot.strikes) {
      const ability = this.catalog.abilities[s.def];
      const strike = strikeKey(s);
      keys.add(strike);
      if (!this.seen.has(strike) && s.origin && ability?.look === 'shells' && s.side === snapshot.viewer) {
        this.flashes.push({ at: s.origin, sinceMs: nowMs });
      }
      if (ability?.look === 'bombs') {
        const known = this.planes.get(strike);
        // `firstInTicks` stops at 0 once the bombs fall: the plane keeps the time it had.
        const firstMs = s.firstInTicks > 0 || !known ? snapshotMs + s.firstInTicks * tickMs : known.firstMs;
        const lineUp = ability.approach.kind === 'airEntry' ? ability.approach.speed * ability.warning : 0;
        const approach = s.origin ? planePath(s.origin, s.from, s.to, lineUp) : known?.approach;
        this.planes.set(strike, { side: s.side, from: s.from, to: s.to, firstMs, endMs: snapshotMs + s.endInTicks * tickMs, impacts: ability.impacts, approach });
      } else if (ability?.look === 'drone' && ability.target.kind === 'area') {
        const key = `${s.side}:${s.from.x},${s.from.y}`;
        if (this.drones.has(key)) continue;
        const arriveMs = snapshotMs + s.firstInTicks * tickMs;
        this.drones.set(key, {
          side: s.side,
          center: s.from,
          radius: ability.target.radius,
          home: s.origin ?? { x: offMapX(s.side, this.bounds), y: s.from.y },
          startMs: nowMs,
          arriveMs,
          endsMs: arriveMs + ability.revealSeconds * TICKS_PER_SECOND * tickMs,
          state: { phase: 'inbound' },
        });
      }
    }
    for (const key of this.seen) if (!keys.has(key)) this.seen.delete(key);
    for (const key of keys) this.seen.add(key);
    this.flashes = this.flashes.filter((f) => nowMs - f.sinceMs < MUZZLE_MS);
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
    for (const f of this.flashes) {
      const t = (time.nowMs - f.sinceMs) / MUZZLE_MS;
      g.circle(f.at.x, f.at.y, MUZZLE_PX * px * (0.6 + 0.8 * t)).fill({ color: BULLET_FLASH, alpha: 0.9 * (1 - t) });
    }
    let n = 0;
    for (const impact of snapshot.incoming) {
      const strike = snapshot.strikes[impact.strike];
      const look = strike && this.catalog.abilities[strike.def]?.look;
      if (!strike || (look !== 'shells' && look !== 'bombs')) continue;
      const landMs = time.snapshotMs + impact.inTicks * time.tickMs;
      // A bomb leaves the plane (its shadow under the plane's); a shell flies on its arc from
      // its gun, or one from overhead in over its side's edge (the map's mask hides it until
      // then).
      const fromGun = look === 'shells' && strike.origin !== undefined;
      const height = (look === 'bombs' ? PLANE_HEIGHT_PX : SHELL_FALL_PX) * px;
      const groundFrom = look === 'bombs' ? this.bombRelease(strike, landMs, px) : (strike.origin ?? shellStart(impact.at, strike.side, this.bounds, height));
      // In sim time: at fast-forward it crosses faster, as the impacts are listed sooner.
      const flightMs = look === 'bombs' ? SHELL_MS : (shellFlightMs(groundFrom, impact.at) * time.tickMs * TICKS_PER_SECOND) / 1000;
      const fraction = shellFraction(landMs - time.nowMs, flightMs);
      if (fraction === undefined) continue;
      const fall = fromGun ? shellArc(groundFrom, impact.at, arcApex(groundFrom, impact.at, height * 2), fraction) : shellFall(groundFrom, impact.at, height, fraction);
      // An enemy's shell shows only over ground the viewer sees.
      if (strike.side !== snapshot.viewer && !groundSeen(snapshot.fog, snapshot.viewer, this.catalog.sightGrid, fall.shadow)) continue;
      g.circle(fall.shadow.x, fall.shadow.y, SHELL_PX.shadow * (0.4 + 0.6 * fraction) * px).fill({
        color: AIRCRAFT_SHADOW,
        alpha: AIRCRAFT_SHADOW_ALPHA * (0.3 + 0.7 * fraction),
      });
      // It points the way it moves: straight from where it showed onto the impact, or along
      // its arc.
      const start = fromGun ? shellArc(groundFrom, impact.at, arcApex(groundFrom, impact.at, height * 2), Math.max(0, fraction - 0.05)).body : shellFall(groundFrom, impact.at, height, 0).body;
      const toward = fromGun ? fall.body : impact.at;
      const d0 = Math.hypot(toward.x - start.x, toward.y - start.y);
      const d = fromGun ? Math.hypot(impact.at.x - groundFrom.x, impact.at.y - groundFrom.y) : d0;
      const dir = d0 > 1e-6 ? { x: (toward.x - start.x) / d0, y: (toward.y - start.y) / d0 } : { x: LIGHT.x, y: LIGHT.y };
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
