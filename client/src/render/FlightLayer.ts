import { Container, Graphics, type Renderer, Sprite, type Texture } from 'pixi.js';
import type { Catalog, TickEvents, Vec2 } from '../bridge/protocol';
import type { Snapshot, StrikeView } from '../bridge/snapshot';
import { type AircraftLook, aircraftLook, AircraftTracks, fallShare, fallSpin, type Pose, puffLook, Trails } from './aircraft';
import { AirFire, airShotPhase, missileAt } from './airFire';
import { chutePose, Chutes } from './chutes';
import {
  arcApex,
  type Bounds,
  groundSeen,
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
} from './flights';
import { direction, gunShells, type MuzzleBlast, muzzleFlash, muzzleOf, muzzleSmoke, MUZZLE_SMOKE_MS } from './guns';
import type { Frame, FrameTime, Layer } from './Layer';
import { bladesAt, Heights, rotorsOf } from './rotors';
import { aircraftArt, SIZE_PX } from './aircraftArt';
import { EDGE } from './unitArt';
import {
  AIRCRAFT_SHADOW,
  AIRCRAFT_SHADOW_ALPHA,
  AIRCRAFT_SHADOW_PX,
  BLAST,
  BLAST_SMOKE,
  BULLET_FLASH,
  GUN_SMOKE,
  HIT_FLASH,
  SHELL,
  SHELL_PX,
  SHELL_STREAK,
  SIDE_TINT,
  TRACER,
} from './palette';

/** Textures are drawn this many times sharper than their screen size. */
const RESOLUTION = 3;
/** The simulation's fixed rate: the catalog's times are in seconds. */
const TICKS_PER_SECOND = 20;
/** How high a plane flies above its shadow, screen px: its bombs fall from there. */
const PLANE_HEIGHT_PX = Math.hypot(AIRCRAFT_SHADOW_PX.x, AIRCRAFT_SHADOW_PX.y);
/** The smallest a muzzle flash is drawn, screen px, so it shows zoomed out. */
const MUZZLE_MIN_PX = 5;
/** A falling aircraft is drawn this much smaller by the time it hits the ground. */
const FALL_SHRINK = 0.3;
/** A falling aircraft's flames, screen px across. */
const FLAMES_PX = 9;
/** A flak round's tracer: how much of its climb it shows at once. */
const TRACER_SHARE = 0.18;
/** Line widths, screen px. */
const TRACER_PX = 1.4;
const TRAIL_PX = 2.2;
/** A bullet's spark on an aircraft it hit, screen px. */
const SPARK_PX = 2;
/** A burst's size, m: a flak burst, a missile's, a downed aircraft's. */
const FLAK_M = 4;
const MISSILE_BURST_M = 6;
const DOWNED_M = 12;
/** A parachute's canopy and its man, screen px across; its cloth. */
const CANOPY_PX = 11;
const TROOPER_PX = 3;
const CANOPY = 0xe9e4d2;
/** A rotor's blades, screen px wide, and its disc's opacity. */
const BLADE_PX = 1.3;
const ROTOR_DISC_ALPHA = 0.14;
/** A missile's white smoke. */
const MISSILE_SMOKE = 0xf2f2ee;
/** A rocket comes down from its plane in this share of a bomb's time. */
const ROCKET_SHARE = 0.5;

/**
 * What comes down and flies over (plan M11.3d, Decision 9; plan M15, Decision 10; plan M18):
 * shells and bombs onto their impacts in the snapshot's `incoming`, drawn under the blasts
 * (`shells`, a layer of its own beside the strikes): a shell straight from its gun, rising and
 * falling over its shadow (an enemy's only over ground the viewer sees, so it comes out of
 * the fog and its gun stays hidden), one from overhead in from its side's edge, a bomb from
 * its plane's line. Over everything else, fog included: every aircraft the snapshot holds (the
 * viewer's own and the enemy's it tracks), drawn between its last two places with its shadow;
 * one damaged trailing black smoke; one shot down spinning, burning and sinking onto its
 * shadow; and the fire at them, tracers and flak bursts from guns, white trails from
 * missiles; helicopters' rotors turning, a transport down on the ground sunk onto its shadow;
 * and paratroopers drifting down under their parachutes (plan M22). Each shell leaving a gun flashes at its muzzle and leaves smoke (an enemy's only
 * where the viewer sees the gun). The same size on screen at every zoom. `drawn` counts
 * what's in the air (the canvas's `data-flights`).
 */
export class FlightLayer implements Layer {
  readonly container = new Container();
  /** The shells' layer: drawn by this one's update, placed beside the strikes. */
  readonly shells: Layer;
  /** How many shells and aircraft the last frame drew. */
  drawn = 0;
  private readonly shellLines = new Graphics();
  /** Under the aircraft: their smoke, the fire at them, their flames. */
  private readonly airLines = new Graphics();
  private readonly bodies = new Container();
  /** Over the aircraft: rotors and parachutes. */
  private readonly over = new Graphics();
  private readonly sprites: Sprite[] = [];
  private readonly textures = new Map<string, Texture>();
  private readonly tracks = new AircraftTracks();
  private readonly trails = new Trails();
  private readonly fire: AirFire;
  private readonly heights = new Heights();
  private readonly chutes = new Chutes();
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
    this.container.addChild(this.airLines, this.bodies, this.over);
    this.fire = new AirFire(catalog.weapons.map((w) => w.look));
  }

  /** The events of the steps behind the snapshot at `tick`: the fire at aircraft, and the
   * aircraft shot down. */
  addEvents(events: readonly TickEvents[], tick: number, tickMs: number): void {
    const now = performance.now();
    this.fire.add(events, tick, tickMs, now);
    this.chutes.add(events, tick, tickMs, now);
  }

  update({ snapshot, camera, time, alpha }: Frame): void {
    const px = 1 / camera.zoom;
    if (snapshot) {
      this.track(snapshot, time);
      this.tracks.update(snapshot.tick, snapshot.aircraft);
    }
    const shells = snapshot ? this.drawShells(snapshot, time, px) : 0;
    const now = performance.now();
    this.fire.expire(now);
    this.trails.expire(now);
    this.chutes.expire(now);
    const over = this.over.clear();
    const g = this.airLines.clear();
    const poses = [...this.tracks.poses(alpha)];
    for (const { key, view, pose } of poses) this.trails.drop(key, aircraftLook(this.catalog.aircraft[view.def]?.id), view, pose.at, now);
    this.drawSmoke(g, now);
    this.drawFire(g, now, px);
    const dt = this.heights.frame(now, new Set(poses.map((p) => p.key)));
    let n = 0;
    for (const { key, view, pose, moved } of poses) {
      const kind = this.catalog.aircraft[view.def];
      const fallTicks = (kind?.fall ?? 4) * TICKS_PER_SECOND;
      const down = fallShare(view, alpha, fallTicks);
      const look = aircraftLook(kind?.id);
      const height = this.heights.of(key, look, moved, dt);
      n = this.aircraft(n, pose, `${look}:${view.side}`, px, height, down);
      if (down === undefined) drawRotors(over, look, pose, px, now);
      if (down !== undefined) this.drawFlames(g, pose, px, down, now);
    }
    this.sprites.forEach((s, i) => (s.visible = i < n));
    this.drawChutes(g, over, now, px);
    this.drawn = shells + n / 2;
  }

  destroy(): void {
    this.shells.container.destroy({ children: true });
    this.container.destroy({ children: true });
    for (const t of this.textures.values()) t.destroy(true);
  }

  /** Each shell that has left its gun: its muzzle's flash and smoke, where the viewer sees
   * it. */
  private track(snapshot: Snapshot, time: FrameTime): void {
    const { nowMs } = time;
    for (const shell of gunShells(snapshot, time, (def) => this.catalog.abilities[def]?.look === 'shells')) {
      if (nowMs < shell.launchMs || this.launched.has(shell.key)) continue;
      const seen = shell.side === snapshot.viewer || groundSeen(snapshot.fog, snapshot.viewer, this.catalog.sightGrid, shell.origin);
      const blast = seen ? { at: muzzleOf(shell.origin, shell.impact), dir: direction(shell.origin, shell.impact), sinceMs: shell.launchMs } : undefined;
      this.launched.set(shell.key, { sinceMs: shell.launchMs, blast });
    }
    for (const [key, m] of this.launched) if (nowMs - m.sinceMs > MUZZLE_SMOKE_MS + SHOT_KEPT_MS) this.launched.delete(key);
  }

  /** The smoke the damaged and the falling leave behind them, under them. */
  private drawSmoke(g: Graphics, now: number): void {
    for (const p of this.trails.puffs) {
      const { radius, alpha } = puffLook(p, now);
      if (alpha <= 0) continue;
      g.circle(p.at.x, p.at.y, radius).fill({ color: p.kind === 'exhaust' ? MISSILE_SMOKE : BLAST_SMOKE, alpha });
    }
  }

  /** The fire at aircraft: a gun's tracers climbing, and a flak gun's puff where they burst (a
   * bullet only sparks on a hit);
   * a missile's trail and its burst; a downed aircraft's burst. */
  private drawFire(g: Graphics, now: number, px: number): void {
    for (const shot of this.fire.shots) {
      const phase = airShotPhase(shot, now);
      if (!phase) continue;
      if (shot.round === 'missile') {
        const t = 'flying' in phase ? phase.flying : 1;
        const fade = 'bursting' in phase ? 1 - phase.bursting : 1;
        const steps = 14;
        const first = missileAt(shot, 0);
        g.moveTo(first.x, first.y);
        for (let i = 1; i <= steps; i++) {
          const p = missileAt(shot, (t * i) / steps);
          g.lineTo(p.x, p.y);
        }
        g.stroke({ width: TRAIL_PX * px, color: MISSILE_SMOKE, alpha: 0.75 * fade, cap: 'round' });
        if ('flying' in phase) {
          const head = missileAt(shot, t);
          g.circle(head.x, head.y, 1.6 * px * 2).fill({ color: BULLET_FLASH });
        } else if (phase.bursting < 0.4) {
          const k = phase.bursting / 0.4;
          g.circle(shot.burst.x, shot.burst.y, MISSILE_BURST_M * (0.5 + k)).fill({ color: shot.hit ? BLAST : HIT_FLASH, alpha: 0.8 * (1 - k) });
        }
      } else if ('flying' in phase) {
        const head = phase.flying;
        const tail = Math.max(0, head - TRACER_SHARE);
        const a = lerpPoint(shot.from, shot.burst, tail);
        const b = lerpPoint(shot.from, shot.burst, head);
        g.moveTo(a.x, a.y).lineTo(b.x, b.y).stroke({ width: TRACER_PX * px, color: TRACER, alpha: 0.9, cap: 'round' });
      } else if (shot.round === 'bullet') {
        g.circle(shot.burst.x, shot.burst.y, SPARK_PX * px).fill({ color: HIT_FLASH, alpha: 0.9 * (1 - phase.bursting) });
      } else {
        const k = phase.bursting;
        if (shot.hit && k < 0.25) g.circle(shot.burst.x, shot.burst.y, FLAK_M * 0.8).fill({ color: HIT_FLASH, alpha: 0.9 * (1 - k * 4) });
        g.circle(shot.burst.x, shot.burst.y, FLAK_M * (0.6 + 0.8 * k)).fill({ color: BLAST_SMOKE, alpha: 0.75 * (1 - k) });
      }
    }
    for (const d of this.fire.downed) {
      const k = Math.min(1, (now - d.startMs) / 900);
      g.circle(d.at.x, d.at.y, DOWNED_M * (0.4 + 0.8 * k)).fill({ color: BLAST_SMOKE, alpha: 0.7 * (1 - k) });
      if (k < 0.4) g.circle(d.at.x, d.at.y, DOWNED_M * (0.3 + k)).fill({ color: BLAST, alpha: 0.9 * (1 - k / 0.4) });
    }
  }

  /** A falling aircraft's flames, flickering on it. */
  private drawFlames(g: Graphics, pose: Pose, px: number, down: number, now: number): void {
    const flicker = 0.75 + 0.25 * Math.sin(now / 45);
    const r = FLAMES_PX * px * (1 - FALL_SHRINK * down) * flicker;
    g.circle(pose.at.x, pose.at.y, r).fill({ color: BLAST, alpha: 0.85 });
    g.circle(pose.at.x, pose.at.y, r * 0.5).fill({ color: BULLET_FLASH, alpha: 0.9 });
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
      // A cruise missile is the aircraft itself, drawn with them.
      if (!strike || (look !== 'shells' && look !== 'bombs' && look !== 'rockets')) continue;
      const landMs = time.snapshotMs + impact.inTicks * time.tickMs;
      // A bomb or a rocket leaves the plane (its shadow under the plane's); a shell flies
      // straight from its gun, or one from overhead in over its side's edge (the map's mask
      // hides it until then).
      const fromPlane = look !== 'shells';
      const fromGun = !fromPlane && strike.origin !== undefined;
      const height = (fromPlane ? PLANE_HEIGHT_PX : SHELL_FALL_PX) * px;
      const groundFrom = fromPlane ? this.bombRelease(strike, impact.at, px) : (strike.origin ?? shellStart(impact.at, strike.side, this.bounds, height));
      // In sim time: at fast-forward it crosses faster, as the impacts are listed sooner. A
      // rocket comes down in half a bomb's time.
      const flightMs = fromPlane
        ? SHELL_MS * (look === 'rockets' ? ROCKET_SHARE : 1)
        : (shellFlightMs(groundFrom, impact.at) * time.tickMs * TICKS_PER_SECOND) / 1000;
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

  /** Where a bomb landing at `landMs` left its plane, on the ground (where its shadow is
   * drawn): `SHELL_MS` back along its line, behind the impact at the plane's speed. Over a
   * point (no line), back the way the plane came from its air entry. */
  private bombRelease(strike: StrikeView, impact: Vec2, px: number): Vec2 {
    const ability = this.catalog.abilities[strike.def];
    const carrier = ability?.carrier ? this.catalog.aircraft[ability.carrier.aircraft] : undefined;
    const back = ((carrier?.speed ?? 0) * SHELL_MS) / 2000;
    const line = Math.hypot(strike.to.x - strike.from.x, strike.to.y - strike.from.y) > 1e-6;
    const start = line ? strike.from : (strike.origin ?? strike.from);
    const dx = (line ? strike.to.x : strike.from.x) - start.x;
    const dy = (line ? strike.to.y : strike.from.y) - start.y;
    const len = Math.hypot(dx, dy);
    const at = len > 1e-6 ? { x: impact.x - (dx / len) * back, y: impact.y - (dy / len) * back } : impact;
    return { x: at.x + AIRCRAFT_SHADOW_PX.x * px, y: at.y + AIRCRAFT_SHADOW_PX.y * px };
  }

  /** The paratroopers on their way down: each one's shadow on the ground, and over it his
   * canopy opening, in his side's color at its middle. */
  private drawChutes(ground: Graphics, over: Graphics, now: number, px: number): void {
    for (const c of this.chutes.chutes) {
      const p = chutePose(c, now);
      if (!p) continue;
      const r = (0.5 * (TROOPER_PX + (CANOPY_PX - TROOPER_PX) * p.open) * (0.85 + 0.3 * p.height)) * px;
      ground
        .circle(p.at.x + AIRCRAFT_SHADOW_PX.x * px * p.height, p.at.y + AIRCRAFT_SHADOW_PX.y * px * p.height, r)
        .fill({ color: AIRCRAFT_SHADOW, alpha: AIRCRAFT_SHADOW_ALPHA });
      over.circle(p.at.x, p.at.y, r).fill({ color: CANOPY }).stroke({ width: 0.8 * px, color: EDGE });
      over.circle(p.at.x, p.at.y, Math.max(0.35 * r, 0.5 * TROOPER_PX * px)).fill(SIDE_TINT[c.side]);
    }
  }

  /** An aircraft and its shadow, as sprites `n` and `n + 1`; the next free one. `height` is
   * how high it's drawn over its shadow (1: flying). One that's falling (`down`, 0–1) sinks
   * onto its shadow, shrinks and spins, darkened. */
  private aircraft(n: number, pose: Pose, key: string, px: number, height: number, down: number | undefined): number {
    const texture = this.texture(key);
    const lift = (1 - (down ?? 0)) * height;
    const shadow = this.sprite(n);
    shadow.texture = texture;
    shadow.tint = AIRCRAFT_SHADOW;
    shadow.alpha = AIRCRAFT_SHADOW_ALPHA;
    shadow.position.set(pose.at.x + AIRCRAFT_SHADOW_PX.x * px * lift, pose.at.y + AIRCRAFT_SHADOW_PX.y * px * lift);
    const body = this.sprite(n + 1);
    body.texture = texture;
    body.tint = down === undefined ? 0xffffff : 0x6a5a50;
    body.position.set(pose.at.x, pose.at.y);
    const heading = pose.heading + (down === undefined ? 0 : fallSpin(down));
    const scale = px * (1 - FALL_SHRINK * (down ?? 0));
    for (const s of [shadow, body]) {
      s.rotation = heading;
      s.scale.set(scale);
    }
    return n + 2;
  }

  private sprite(i: number): Sprite {
    let sprite = this.sprites[i];
    if (!sprite) {
      sprite = new Sprite({ anchor: 0.5 });
      this.sprites.push(sprite);
      this.bodies.addChild(sprite);
    }
    return sprite;
  }

  /** An aircraft's silhouette (by its look), nose to +x, with its side's marks, drawn once. */
  private texture(key: string): Texture {
    const cached = this.textures.get(key);
    if (cached) return cached;
    const [kind, sideText] = key.split(':');
    const mark = SIDE_TINT[sideText === '1' ? 1 : 0];
    const { g, frame } = aircraftArt(kind as AircraftLook, mark);
    const texture = this.renderer.generateTexture({ target: g, frame, resolution: RESOLUTION, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }
}

/** A helicopter's rotors, turning over their discs. */
function drawRotors(g: Graphics, look: AircraftLook, pose: Pose, px: number, now: number): void {
  for (const rotor of rotorsOf(look)) {
    const { hub, tips, radius } = bladesAt(rotor, pose.at, pose.heading, SIZE_PX[look] * px, now);
    g.circle(hub.x, hub.y, radius).fill({ color: AIRCRAFT_SHADOW, alpha: ROTOR_DISC_ALPHA });
    for (const tip of tips) g.moveTo(hub.x, hub.y).lineTo(tip.x, tip.y);
    g.stroke({ width: BLADE_PX * px, color: EDGE, alpha: 0.85 });
    g.circle(hub.x, hub.y, 1.3 * px).fill(EDGE);
  }
}

/** How long a shell's launch is remembered after its smoke is gone, ms: longer than it's
 * listed, so it never flashes twice. */
const SHOT_KEPT_MS = 3000;

function lerpPoint(a: Vec2, b: Vec2, t: number): Vec2 {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}
