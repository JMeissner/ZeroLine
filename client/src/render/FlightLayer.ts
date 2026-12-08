import { Container, Graphics, type Renderer, Sprite, type Texture } from 'pixi.js';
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
  type Fall,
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
import { direction, gunShells, type MuzzleBlast, muzzleFlash, muzzleOf, muzzleSmoke, MUZZLE_SMOKE_MS } from './guns';
import type { Frame, FrameTime, Layer } from './Layer';
import { droneArt, planeArt } from './unitArt';
import {
  AIRCRAFT_SHADOW,
  AIRCRAFT_SHADOW_ALPHA,
  AIRCRAFT_SHADOW_PX,
  BULLET_FLASH,
  DRONE_PX,
  GUN_SMOKE,
  HIT_FLASH,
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
/** The smallest a muzzle flash is drawn, screen px, so it shows zoomed out. */
const MUZZLE_MIN_PX = 5;

/**
 * What comes down and flies over (plan M11.3d, Decision 9; plan M15, Decision 10; the
 * timing in `flights.ts`): shells and bombs onto their impacts in the snapshot's
 * `incoming`, drawn under the blasts (`shells`, a layer of its own beside the strikes): a
 * shell straight from its gun, rising and falling over its shadow (an enemy's only over ground the viewer sees, so it comes
 * out of the fog and its gun stays hidden), one
 * from overhead in from its side's edge; each air strike's plane, in from its air entry, and
 * each recon drone, out from its station, over everything else, fog included, with a shadow. Each shell
 * leaving a gun flashes at its muzzle and leaves smoke (an enemy's only where the viewer sees
 * the gun).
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
  /** The shells that have left their guns (by `GunShell.key`), and their muzzles' blasts. */
  private readonly launched = new Map<string, { sinceMs: number; blast: MuzzleBlast | undefined }>();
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
    for (const s of snapshot.strikes) {
      const ability = this.catalog.abilities[s.def];
      const strike = strikeKey(s);
      if (ability?.look === 'bombs') {
        const known = this.planes.get(strike);
        // `firstInTicks` stops at 0 once the bombs fall: the plane keeps the time it had.
        const firstMs = s.firstInTicks > 0 || !known ? snapshotMs + s.firstInTicks * tickMs : known.firstMs;
        let approach = known?.approach;
        if (s.origin && ability.approach.kind === 'airEntry' && (s.firstInTicks > 0 || !approach)) {
          // As the sim times it: the flight from the entry to the run's start at its speed,
          // then the warning; the plane lines up for the warning's length.
          const { speed } = ability.approach;
          const flightTicks = Math.ceil((Math.hypot(s.from.x - s.origin.x, s.from.y - s.origin.y) / Math.max(1, speed)) * TICKS_PER_SECOND);
          const castMs = firstMs - (flightTicks + ability.warning * TICKS_PER_SECOND) * tickMs;
          approach = { path: approach?.path ?? planePath(s.origin, s.from, s.to, speed * ability.warning), castMs };
        }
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
    // A shell that has left its gun: its muzzle's flash and smoke, where the viewer sees it.
    for (const shell of gunShells(snapshot, time, (def) => this.catalog.abilities[def]?.look === 'shells')) {
      if (nowMs < shell.launchMs || this.launched.has(shell.key)) continue;
      const seen = shell.side === snapshot.viewer || groundSeen(snapshot.fog, snapshot.viewer, this.catalog.sightGrid, shell.origin);
      const blast = seen ? { at: muzzleOf(shell.origin, shell.impact), dir: direction(shell.origin, shell.impact), sinceMs: shell.launchMs } : undefined;
      this.launched.set(shell.key, { sinceMs: shell.launchMs, blast });
    }
    for (const [key, m] of this.launched) if (nowMs - m.sinceMs > MUZZLE_SMOKE_MS + SHOT_KEPT_MS) this.launched.delete(key);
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

  /** Each gun's muzzle flash and smoke; each shell or bomb in the air: its shadow, and the
   * shell with its streak behind. A shell from a gun flies straight from it (seen from above)
   * over its last stretch, its shadow cast away from it the higher it is; one from overhead,
   * or a bomb, comes down from high up onto its point (`shellFall`). How many were drawn. */
  private drawShells(snapshot: Snapshot, time: FrameTime, px: number): number {
    const g = this.shellLines.clear();
    const blasts = [...this.launched.values()].flatMap((l) => (l.blast ? [l.blast] : []));
    for (const m of blasts) {
      for (const p of muzzleSmoke(m, time.nowMs)) g.circle(p.at.x, p.at.y, p.radius).fill({ color: GUN_SMOKE, alpha: p.alpha });
    }
    for (const m of blasts) {
      const f = muzzleFlash(m, time.nowMs);
      if (!f) continue;
      for (const jet of f.jets) g.poly(jet).fill({ color: HIT_FLASH, alpha: 0.9 * f.alpha });
      g.circle(m.at.x, m.at.y, Math.max(0.6, MUZZLE_MIN_PX * px * 0.5)).fill({ color: BULLET_FLASH, alpha: f.alpha });
    }
    let n = 0;
    for (const impact of snapshot.incoming) {
      const strike = snapshot.strikes[impact.strike];
      const look = strike && this.catalog.abilities[strike.def]?.look;
      if (!strike || (look !== 'shells' && look !== 'bombs')) continue;
      const landMs = time.snapshotMs + impact.inTicks * time.tickMs;
      // A bomb leaves the plane (its shadow under the plane's); a shell flies straight from
      // its gun, or one from overhead in over its side's edge (the map's mask hides it until
      // then).
      const fromGun = look === 'shells' && strike.origin !== undefined;
      const height = (look === 'bombs' ? PLANE_HEIGHT_PX : SHELL_FALL_PX) * px;
      const groundFrom = look === 'bombs' ? this.bombRelease(strike, landMs, px) : (strike.origin ?? shellStart(impact.at, strike.side, this.bounds, height));
      // In sim time: at fast-forward it crosses faster, as the impacts are listed sooner.
      const flightMs = look === 'bombs' ? SHELL_MS : (shellFlightMs(groundFrom, impact.at) * time.tickMs * TICKS_PER_SECOND) / 1000;
      const fraction = shellFraction(landMs - time.nowMs, flightMs);
      if (fraction === undefined) continue;
      const fall: Fall = fromGun ? shellArc(groundFrom, impact.at, arcApex(groundFrom, impact.at, height * 2), fraction) : shellFall(groundFrom, impact.at, height, fraction);
      // An enemy's shell shows only over ground the viewer sees.
      if (strike.side !== snapshot.viewer && !groundSeen(snapshot.fog, snapshot.viewer, this.catalog.sightGrid, fall.body)) continue;
      const size = px * (1 + (SHELL_HIGH_SCALE * fall.lift) / Math.max(height, 1e-6));
      g.circle(fall.shadow.x, fall.shadow.y, SHELL_PX.shadow * 0.6 * size).fill({
        color: AIRCRAFT_SHADOW,
        alpha: AIRCRAFT_SHADOW_ALPHA * (fromGun ? 1 : 0.3 + 0.7 * fraction),
      });
      // It points the way it moves: straight on from its gun, or from where it showed onto
      // the impact.
      const start = fromGun ? groundFrom : shellFall(groundFrom, impact.at, height, 0).body;
      const dir = Math.hypot(impact.at.x - start.x, impact.at.y - start.y) > 1e-6 ? direction(start, impact.at) : { x: LIGHT.x, y: LIGHT.y };
      const at = fall.body;
      const tail = Math.min(SHELL_PX.streak * size, Math.hypot(at.x - start.x, at.y - start.y));
      g.moveTo(at.x - dir.x * tail, at.y - dir.y * tail)
        .lineTo(at.x, at.y)
        .stroke({ width: SHELL_PX.width * 0.75 * size, color: SHELL_STREAK, alpha: 0.6, cap: 'round' });
      const [l, w] = [(SHELL_PX.length / 2) * size, (SHELL_PX.width / 2) * size];
      g.poly([
        at.x + dir.x * l,
        at.y + dir.y * l,
        at.x + dir.x * l * 0.4 - dir.y * w,
        at.y + dir.y * l * 0.4 + dir.x * w,
        at.x - dir.x * l - dir.y * w,
        at.y - dir.y * l + dir.x * w,
        at.x - dir.x * l + dir.y * w,
        at.y - dir.y * l - dir.x * w,
        at.x + dir.x * l * 0.4 + dir.y * w,
        at.y + dir.y * l * 0.4 - dir.x * w,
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
    const { g, frame } = kind === 'plane' ? planeArt(PLANE_PX, mark) : droneArt(DRONE_PX, mark);
    const texture = this.renderer.generateTexture({ target: g, frame, resolution: RESOLUTION, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }
}

/** How long a shell's launch is remembered after its smoke is gone, ms: longer than it's
 * listed, so it never flashes twice. */
const SHOT_KEPT_MS = 3000;

function strikeKey(s: StrikeView): string {
  return `${s.side}:${s.def}:${s.from.x},${s.from.y}:${s.to.x},${s.to.y}`;
}

function near(a: Vec2, b: Vec2): boolean {
  return Math.abs(a.x - b.x) <= SAME_POINT_M && Math.abs(a.y - b.y) <= SAME_POINT_M;
}
