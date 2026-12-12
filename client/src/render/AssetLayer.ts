import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import type { Catalog, MapDef, Vec2 } from '../bridge/protocol';
import { sameRef, type Snapshot, type StructureView } from '../bridge/snapshot';
import {
  ammoPips,
  assetRules,
  type AssetRules,
  type Building,
  BUILDING_M,
  buildingOf,
  reloadLeft,
  restingFacing,
  sandbagArcs,
  slew,
} from './assets';
import { dotLook } from './dots';
import { gunShells, recoil } from './guns';
import type { Frame, FrameTime, Layer } from './Layer';
import { AMMO_FULL, AMMO_SPENT, GUN_PIT, NET, NET_EDGE, PAD, PAD_EDGE, PAD_MARK, RELOAD_RING, SANDBAGS, SANDBAGS_EDGE, SIDE_TINT, SITE } from './palette';
import { droneArt } from './aircraftArt';
import { BARREL, EDGE, FRONT_BAND, hullArt, MARGIN_PX, TURRET_PIVOT_PX, turretArt } from './unitArt';
import type { HullLook, TurretLook } from './unitLooks';
import { HULL_PX, TURRET_RING_PX } from './vehicles';

/** The reload ring and ammo pips, screen px. */
const RING_PX = 2.5;
const PIP_PX = 2.2;
/** How fast a gun turns onto its target, rad per s. */
const GUN_SLEW = 1.2;
/** A strike comes from a building when its origin is this close to the building's middle, m. */
const SAME_POINT_M = 0.5;
/** How strongly a building that has no rounds left is drawn. */
const EMPTY_ALPHA = 0.55;
/** The parked drone's texture size, px. */
const DRONE_TEXTURE_PX = 64;

const GUN_HULL: HullLook = { kind: 'trail', width: BUILDING_M.gun.width };
const GUN_TURRET: TurretLook = { shape: 'shield', pivot: BUILDING_M.gun.pivot, size: BUILDING_M.gun.shield, barrel: BUILDING_M.gun.barrel };
const TRUCK: HullLook = { kind: 'box', width: BUILDING_M.station.truck.width };
const COMMAND: HullLook = { kind: 'box', width: BUILDING_M.post.vehicle.width };
const TRAILER: HullLook = { kind: 'box', width: BUILDING_M.radar.trailer.width };
/** The radar's antenna texture: `ANTENNA_PX` across, its face this share of that deep. */
const ANTENNA_PX = 96;
const ANTENNA_DEPTH = 0.13;

/** One building's sprites: its body (a gun's carriage, the station's truck, the post's
 * vehicle), a gun's turret, and the station's parked drone. */
type Drawn = { root: Container; body: Sprite; turret: Sprite; drone: Sprite };

/** What a gun remembers across frames: which way it points, and when it last fired. */
type GunState = { bearing: number; shotMs: number };

/**
 * An ability's buildings (plan M15), drawn as the units are: the gun or vehicle in its
 * side's color with grey edges (selected darker), on ground in the map's colors. An
 * artillery gun on its carriage in a pit ringed with sandbags, turning onto each target and
 * recoiling as each shell leaves it; a drone station's truck by its concrete pad, its drone
 * parked on the landing ring while it's home; an air control post's command vehicle, with
 * its dish and mast, in its ring of sandbags; an air search radar's trailer with its wide bar
 * antenna sweeping slowly round (plan M19); a helipad's square pad with its circle and H, its
 * side's color round the rim, and a camouflage-net tent beside it (plan M22); the command post's sandbagged bunker with a
 * dish, a radio mast and its side's flag (plan M24). A site engineers are building shows faint,
 * firmer as it's built, inside its outline. The viewer's own show their reload as a ring
 * that empties and a pip per round left; one with no rounds left is drawn faded. Before it
 * fires, each faces the middle of the map.
 */
export class AssetLayer implements Layer {
  readonly container = new Container();
  private readonly ground = new Graphics();
  private readonly over = new Graphics();
  private readonly sprites = new Container();
  private readonly drawn: Drawn[] = [];
  private readonly textures = new Map<string, Texture>();
  private readonly guns = new Map<string, GunState>();
  private readonly rules: Map<number, AssetRules>;
  private readonly bounds: { width: number; height: number };
  private lastMs: number | undefined;

  constructor(
    private readonly renderer: Renderer,
    private readonly map: MapDef,
    private readonly catalog: Catalog,
  ) {
    this.rules = assetRules(catalog);
    this.bounds = { width: map.width * map.cellSize, height: map.height * map.cellSize };
    this.container.addChild(this.ground, this.sprites, this.over);
  }

  update({ snapshot, camera, marks, time }: Frame): void {
    const ground = this.ground.clear();
    const over = this.over.clear();
    const px = 1 / camera.zoom;
    const dt = this.lastMs === undefined ? 0 : Math.min(100, Math.max(0, time.nowMs - this.lastMs));
    this.lastMs = time.nowMs;
    let n = 0;
    const seen = new Set<string>();
    for (const s of snapshot?.structures ?? []) {
      const building = buildingOf(this.catalog.structures[s.def]?.id);
      if (!building || !snapshot) continue;
      const key = `${s.ref.index}:${s.ref.version}`;
      seen.add(key);
      const at = this.center(s);
      const facing = building === 'gun' ? this.aimGun(key, at, snapshot, time, dt) : restingFacing(at, this.bounds);
      const d = this.sprite(n++);
      this.draw(ground, d, building, s, at, facing, sameRef(s.ref, marks.structure), time.nowMs);
      this.reload(over, s, at, building, px);
    }
    for (const key of this.guns.keys()) if (!seen.has(key)) this.guns.delete(key);
    for (const d of this.drawn.splice(n)) d.root.destroy({ children: true });
  }

  destroy(): void {
    this.container.destroy({ children: true });
    for (const t of this.textures.values()) t.destroy(true);
  }

  private center(s: StructureView): Vec2 {
    const cs = this.map.cellSize;
    const { x, y, width, height } = s.area;
    return { x: (x + width / 2) * cs, y: (y + height / 2) * cs };
  }

  /** Turns the gun at `at` toward its strike's target (or keeps it where it was) and notes
   * its latest shot; its bearing now. */
  private aimGun(key: string, at: Vec2, snapshot: Snapshot, time: FrameTime, dt: number): number {
    let gun = this.guns.get(key);
    if (!gun) {
      gun = { bearing: restingFacing(at, this.bounds), shotMs: -Infinity };
      this.guns.set(key, gun);
    }
    let target = gun.bearing;
    for (const s of snapshot.strikes) {
      if (!s.origin || !near(s.origin, at) || this.catalog.abilities[s.def]?.look !== 'shells') continue;
      target = Math.atan2(s.from.y - at.y, s.from.x - at.x);
    }
    const shells = (def: number) => this.catalog.abilities[def]?.look === 'shells';
    for (const shell of gunShells(snapshot, time, shells)) {
      if (near(shell.origin, at) && shell.launchMs <= time.nowMs) gun.shotMs = Math.max(gun.shotMs, shell.launchMs);
    }
    gun.bearing = slew(gun.bearing, target, (GUN_SLEW * dt) / 1000);
    return gun.bearing;
  }

  private draw(ground: Graphics, d: Drawn, building: Building, s: StructureView, at: Vec2, facing: number, selected: boolean, nowMs: number): void {
    const cells = s.area.width * s.area.height;
    const site = s.built < cells;
    const tint = dotLook(s.side, 'steady', selected).tint;
    const alpha = site ? 0.2 + 0.5 * (s.built / cells) : s.asset?.ammo === 0 ? EMPTY_ALPHA : 1;
    d.root.position.set(at.x, at.y);
    d.root.alpha = alpha;
    d.turret.visible = false;
    d.drone.visible = false;
    d.body.visible = building !== 'tower' && building !== 'helipad' && building !== 'command';
    if (site) {
      const cs = this.map.cellSize;
      ground.rect(s.area.x * cs, s.area.y * cs, s.area.width * cs, s.area.height * cs).stroke({ width: 0.3, color: SITE, alpha: 0.7 });
    }
    const groundAlpha = site ? 0.5 : 1;
    switch (building) {
      case 'gun': {
        this.sandbags(ground, at, BUILDING_M.pit.gun, restingFacing(at, this.bounds), groundAlpha, true);
        const { length } = BUILDING_M.gun;
        this.body(d.body, this.hull('gun', GUN_HULL), length, facing, tint, { x: 0, y: 0 });
        const gun = this.guns.get(`${s.ref.index}:${s.ref.version}`);
        const back = gun ? recoil(nowMs - gun.shotMs) : 0;
        const pivot = BUILDING_M.gun.pivot * length - back;
        d.turret.texture = this.turret();
        d.turret.anchor.set(TURRET_PIVOT_PX / d.turret.texture.width, 0.5);
        d.turret.position.set(Math.cos(facing) * pivot, Math.sin(facing) * pivot);
        d.turret.rotation = facing;
        d.turret.scale.set((BUILDING_M.gun.shield * BUILDING_M.gun.width * length) / (2 * TURRET_RING_PX));
        d.turret.tint = tint;
        d.turret.visible = true;
        break;
      }
      case 'station': {
        const { truck, ring, drone } = BUILDING_M.station;
        const half = (Math.min(s.area.width, s.area.height) * this.map.cellSize) / 2 - 0.3;
        const [cos, sin] = [Math.cos(facing), Math.sin(facing)];
        const corners = [
          [-half, -half],
          [half, -half],
          [half, half],
          [-half, half],
        ].flatMap(([x, y]) => [at.x + (x ?? 0) * cos - (y ?? 0) * sin, at.y + (x ?? 0) * sin + (y ?? 0) * cos]);
        ground.poly(corners).fill({ color: PAD, alpha: groundAlpha }).stroke({ width: 0.25, color: PAD_EDGE, alpha: groundAlpha });
        const spot = { x: at.x + cos * ring.at, y: at.y + sin * ring.at };
        ground.circle(spot.x, spot.y, ring.radius).stroke({ width: 0.3, color: PAD_MARK, alpha: groundAlpha });
        ground.circle(spot.x, spot.y, 0.25).fill({ color: PAD_MARK, alpha: groundAlpha });
        this.body(d.body, this.hull('truck', TRUCK), truck.length, facing + Math.PI / 2, tint, { x: cos * truck.at, y: sin * truck.at });
        // The drone, parked while it's home: an enemy's always (the viewer can't tell).
        const home = !site && (s.asset === undefined || s.asset.readyInTicks === 0);
        if (home) {
          d.drone.texture = this.droneTexture(s.side);
          d.drone.anchor.set(0.5);
          d.drone.position.set(cos * ring.at, sin * ring.at);
          d.drone.rotation = facing;
          d.drone.scale.set(drone / DRONE_TEXTURE_PX);
          d.drone.visible = true;
        }
        break;
      }
      case 'post':
        this.sandbags(ground, at, BUILDING_M.pit.post, facing, groundAlpha, false);
        this.body(d.body, this.hull('command', COMMAND), BUILDING_M.post.vehicle.length, facing, tint, { x: 0, y: 0 });
        break;
      case 'radar': {
        const { trailer, antenna, sweep } = BUILDING_M.radar;
        this.body(d.body, this.hull('trailer', TRAILER), trailer.length, facing, tint, { x: 0, y: 0 });
        d.turret.texture = this.antenna();
        d.turret.anchor.set(0.5);
        d.turret.position.set(0, 0);
        d.turret.rotation = site ? facing + Math.PI / 2 : facing + ((nowMs / 1000) * sweep) % (2 * Math.PI);
        d.turret.scale.set(antenna / ANTENNA_PX);
        d.turret.tint = tint;
        d.turret.visible = true;
        break;
      }
      case 'command':
        this.commandPost(ground, s, at, tint, groundAlpha);
        break;
      case 'helipad':
        this.helipad(ground, s, at, facing, tint, groundAlpha);
        break;
      case 'tower': {
        // From above: its four legs splayed to the footprint's corners, the cabin on top, and
        // the cross of its roof.
        const half = (Math.min(s.area.width, s.area.height) * this.map.cellSize) / 2;
        const { cabin, leg } = BUILDING_M.tower;
        for (const [x, y] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) {
          ground.moveTo(at.x + x * cabin, at.y + y * cabin).lineTo(at.x + x * (half - leg), at.y + y * (half - leg));
        }
        ground.stroke({ width: leg, color: EDGE, alpha: groundAlpha });
        ground.rect(at.x - cabin, at.y - cabin, 2 * cabin, 2 * cabin).fill({ color: tint, alpha: groundAlpha }).stroke({ width: 0.2, color: EDGE, alpha: groundAlpha });
        ground
          .moveTo(at.x - cabin, at.y - cabin)
          .lineTo(at.x + cabin, at.y + cabin)
          .moveTo(at.x + cabin, at.y - cabin)
          .lineTo(at.x - cabin, at.y + cabin)
          .stroke({ width: 0.12, color: EDGE, alpha: groundAlpha });
        break;
      }
    }
  }

  /** The command post, seen from above: trodden ground, the bunker's roof in its side's color
   * inside a wall of sandbags, the dish and the stayed mast on it, and the flag at its corner.
   * It doesn't turn: its flag always flies to the right. */
  private commandPost(g: Graphics, s: StructureView, at: Vec2, tint: number, alpha: number): void {
    const { bunker, dish, mast, flag } = BUILDING_M.command;
    const cs = this.map.cellSize;
    const [x, y, w, h] = [s.area.x * cs, s.area.y * cs, s.area.width * cs, s.area.height * cs];
    g.roundRect(x + 0.2, y + 0.2, w - 0.4, h - 0.4, 0.8).fill({ color: GUN_PIT, alpha: 0.35 * alpha });
    const roof = { x: at.x - bunker.x, y: at.y + 0.5 - bunker.y, width: 2 * bunker.x, height: 2 * bunker.y };
    const out = bunker.wall;
    g.roundRect(roof.x - out, roof.y - out, roof.width + 2 * out, roof.height + 2 * out, out).fill({ color: SANDBAGS, alpha }).stroke({ width: 0.2, color: SANDBAGS_EDGE, alpha });
    // The joints between the bags, all round.
    for (let i = 1; i * 1.1 < roof.width + out; i++) {
      const bx = roof.x - out + i * 1.1;
      g.moveTo(bx, roof.y - out).lineTo(bx, roof.y).moveTo(bx, roof.y + roof.height).lineTo(bx, roof.y + roof.height + out);
    }
    for (let i = 1; i * 1.1 < roof.height + out; i++) {
      const by = roof.y - out + i * 1.1;
      g.moveTo(roof.x - out, by).lineTo(roof.x, by).moveTo(roof.x + roof.width, by).lineTo(roof.x + roof.width + out, by);
    }
    g.stroke({ width: 0.12, color: SANDBAGS_EDGE, alpha });
    g.rect(roof.x, roof.y, roof.width, roof.height).fill({ color: tint, alpha }).stroke({ width: 0.22, color: EDGE, alpha });
    const middle = { x: at.x, y: at.y + 0.5 };
    const d = { x: middle.x + dish.x, y: middle.y + dish.y };
    g.circle(d.x, d.y, dish.r).fill({ color: FRONT_BAND, alpha }).stroke({ width: 0.2, color: EDGE, alpha });
    g.moveTo(d.x, d.y).lineTo(d.x + dish.r * 0.9, d.y - dish.r * 0.5).stroke({ width: 0.15, color: BARREL, alpha });
    const m = { x: middle.x + mast.x, y: middle.y + mast.y };
    for (const [dx, dy] of [[-1, -0.8], [1, -0.8], [0, 1.2]] as const) g.moveTo(m.x, m.y).lineTo(m.x + dx * mast.stay, m.y + dy * mast.stay);
    g.stroke({ width: 0.1, color: EDGE, alpha });
    g.circle(m.x, m.y, 0.28).fill({ color: BARREL, alpha });
    const f = { x: at.x + flag.x - flag.width, y: at.y + flag.y };
    g.moveTo(f.x, f.y).lineTo(f.x, f.y + flag.pole).stroke({ width: 0.2, color: BARREL, alpha });
    g.poly([f.x, f.y, f.x + flag.width, f.y + flag.height * 0.2, f.x + flag.width * 0.85, f.y + flag.height * 0.6, f.x + flag.width, f.y + flag.height, f.x, f.y + flag.height]);
    g.fill({ color: tint, alpha }).stroke({ width: 0.12, color: EDGE, alpha });
  }

  /** A helipad: its square pad, the rim in its side's color, the circle and the H; and the net
   * tent behind it, away from the way it faces, its poles and ridge showing through. */
  private helipad(g: Graphics, s: StructureView, at: Vec2, facing: number, tint: number, alpha: number): void {
    const { ring, h, tent } = BUILDING_M.helipad;
    const cs = this.map.cellSize;
    const [x, y, w, d] = [s.area.x * cs, s.area.y * cs, s.area.width * cs, s.area.height * cs];
    // The tent stands on the side of the pad away from the fight: left or right, whole.
    const back = Math.cos(facing) >= 0 ? -1 : 1;
    const tx = at.x + back * (w / 2 + tent.gap + tent.width / 2);
    g.rect(tx - tent.width / 2, at.y - tent.length / 2, tent.width, tent.length).fill({ color: NET, alpha }).stroke({ width: 0.2, color: NET_EDGE, alpha });
    for (let i = 1; i < 6; i++) {
      const ny = at.y - tent.length / 2 + (i * tent.length) / 6;
      g.moveTo(tx - tent.width / 2, ny).lineTo(tx + tent.width / 2, ny - 0.5);
    }
    g.moveTo(tx, at.y - tent.length / 2).lineTo(tx, at.y + tent.length / 2).stroke({ width: 0.12, color: NET_EDGE, alpha });
    g.rect(x + 0.25, y + 0.25, w - 0.5, d - 0.5).fill({ color: PAD, alpha }).stroke({ width: 0.5, color: tint, alpha });
    g.circle(at.x, at.y, ring).stroke({ width: 0.4, color: PAD_MARK, alpha });
    g.moveTo(at.x - h.x, at.y - h.y).lineTo(at.x - h.x, at.y + h.y);
    g.moveTo(at.x + h.x, at.y - h.y).lineTo(at.x + h.x, at.y + h.y);
    g.moveTo(at.x - h.x, at.y).lineTo(at.x + h.x, at.y).stroke({ width: 0.55, color: PAD_MARK, alpha });
  }

  /** A ring of sandbags round `at`, open at the back of `facing`; a gun's with its pit dug
   * inside. */
  private sandbags(g: Graphics, at: Vec2, radius: number, facing: number, alpha: number, pit: boolean): void {
    if (pit) g.circle(at.x, at.y, radius - 0.3).fill({ color: GUN_PIT, alpha: 0.55 * alpha });
    const arcs = sandbagArcs(facing, BUILDING_M.pit.gap, 11);
    for (const [a, b] of arcs) g.moveTo(at.x + Math.cos(a) * radius, at.y + Math.sin(a) * radius).arc(at.x, at.y, radius, a, b);
    g.stroke({ width: 0.95, color: SANDBAGS_EDGE, alpha, cap: 'round' });
    for (const [a, b] of arcs) g.moveTo(at.x + Math.cos(a) * radius, at.y + Math.sin(a) * radius).arc(at.x, at.y, radius, a, b);
    g.stroke({ width: 0.65, color: SANDBAGS, alpha, cap: 'round' });
  }

  /** A body sprite `length` m long, turned to `rotation`, at `offset` from the building's
   * middle. */
  private body(sprite: Sprite, texture: Texture, length: number, rotation: number, tint: number, offset: Vec2): void {
    sprite.texture = texture;
    sprite.anchor.set(0.5);
    sprite.position.set(offset.x, offset.y);
    sprite.rotation = rotation;
    sprite.scale.set(length / HULL_PX);
    sprite.tint = tint;
  }

  /** The viewer's own building's reload ring and ammo pips. */
  private reload(g: Graphics, s: StructureView, at: Vec2, building: Building, px: number): void {
    const rules = this.rules.get(s.def);
    if (!s.asset || !rules) return;
    const size = Math.min(s.area.width, s.area.height) * this.map.cellSize;
    const left = reloadLeft(s.asset.readyInTicks, rules.reloadTicks);
    if (left > 0) {
      // Outside its ring of sandbags, where it has one.
      const pit = building === 'gun' ? BUILDING_M.pit.gun : building === 'post' ? BUILDING_M.pit.post : 0;
      const ring = Math.max(size * 0.5, pit + 0.6) + RING_PX * px;
      const start = -Math.PI / 2;
      g.moveTo(at.x + Math.cos(start) * ring, at.y + Math.sin(start) * ring)
        .arc(at.x, at.y, ring, start, start + left * 2 * Math.PI)
        .stroke({ width: RING_PX * px, color: RELOAD_RING });
    }
    const pips = ammoPips(s.asset.ammo, rules.rounds);
    const step = PIP_PX * 2.4 * px;
    const y0 = at.y + size / 2 + PIP_PX * 2 * px;
    pips.forEach((full, i) => {
      g.circle(at.x + (i - (pips.length - 1) / 2) * step, y0, PIP_PX * px).fill(full ? AMMO_FULL : AMMO_SPENT);
    });
  }

  private sprite(n: number): Drawn {
    let d = this.drawn[n];
    if (!d) {
      const root = new Container();
      d = { root, body: new Sprite(), turret: new Sprite(), drone: new Sprite() };
      root.addChild(d.body, d.turret, d.drone);
      this.sprites.addChild(root);
      this.drawn.push(d);
    }
    return d;
  }

  /** A body's texture: the gun's carriage, the station's truck or the post's command
   * vehicle, each a box with its antennas, or the radar's trailer: a box on its axle with
   * its drawbar to the front. */
  private hull(key: 'gun' | 'truck' | 'command' | 'trailer', look: HullLook): Texture {
    return this.cached(key, () => {
      const art = hullArt(look);
      if (key === 'trailer') {
        const { g } = art;
        const w = HULL_PX * look.width;
        const mid = MARGIN_PX + w / 2;
        g.moveTo(MARGIN_PX + HULL_PX * 0.92, mid).lineTo(MARGIN_PX + HULL_PX, mid).stroke({ width: 3, color: EDGE });
        for (const y of [MARGIN_PX - 1, MARGIN_PX + w - 2]) g.roundRect(MARGIN_PX + HULL_PX * 0.42, y, HULL_PX * 0.16, 3, 1).fill(BARREL);
        g.circle(MARGIN_PX + HULL_PX / 2, mid, w * 0.28).fill(FRONT_BAND).stroke({ width: 1.5, color: EDGE });
      } else if (key !== 'gun') {
        const { g } = art;
        const w = HULL_PX * look.width;
        const mid = MARGIN_PX + w / 2;
        // A dish at the back, on its mount.
        const dish = { x: MARGIN_PX + HULL_PX * (key === 'command' ? 0.32 : 0.28), r: w * (key === 'command' ? 0.36 : 0.3) };
        g.circle(dish.x, mid, dish.r).fill(FRONT_BAND).stroke({ width: 2, color: EDGE });
        g.moveTo(dish.x, mid).lineTo(dish.x + dish.r * 0.9, mid - dish.r * 0.5).stroke({ width: 1.5, color: BARREL });
        g.circle(dish.x, mid, 2).fill(BARREL);
        // A mast, its stays out to the corners of the roof.
        const mast = { x: MARGIN_PX + HULL_PX * (key === 'command' ? 0.62 : 0.6), r: key === 'command' ? 3 : 2.2 };
        const reach = w * 0.38;
        for (const [dx, dy] of [
          [-1, -1],
          [1, -1],
          [0, 1],
        ] as const) {
          g.moveTo(mast.x, mid).lineTo(mast.x + dx * reach, mid + dy * reach);
        }
        g.stroke({ width: 1, color: EDGE });
        g.circle(mast.x, mid, mast.r).fill(BARREL);
      }
      return art;
    });
  }

  /** The radar's antenna, seen from above: a long, shallow bar of radiating elements across
   * its mount, its face to +x. */
  private antenna(): Texture {
    return this.cached('radar-antenna', () => {
      const [width, depth] = [ANTENNA_PX, ANTENNA_PX * ANTENNA_DEPTH];
      const g = new Graphics();
      const [x0, y0] = [MARGIN_PX, MARGIN_PX];
      g.rect(x0 + depth * 0.25, y0, depth * 0.5, width).fill(0xffffff).stroke({ width: 1.5, color: EDGE });
      for (let i = 1; i < 12; i++) g.rect(x0 + depth * 0.25, y0 + (i * width) / 12 - 0.6, depth * 0.5, 1.2).fill(EDGE);
      g.rect(x0 + depth * 0.75, y0 + width * 0.05, depth * 0.2, width * 0.9).fill(FRONT_BAND);
      g.circle(x0 + depth * 0.5, y0 + width / 2, depth * 0.5).fill(0xffffff).stroke({ width: 1.5, color: EDGE });
      return { g, frame: new Rectangle(0, 0, depth + 2 * MARGIN_PX, width + 2 * MARGIN_PX) };
    });
  }

  private turret(): Texture {
    return this.cached('gun-turret', () => turretArt(GUN_TURRET));
  }

  private droneTexture(side: number): Texture {
    return this.cached(`drone:${side}`, () => droneArt(DRONE_TEXTURE_PX, SIDE_TINT[side === 1 ? 1 : 0]));
  }

  private cached(key: string, draw: () => ReturnType<typeof hullArt>): Texture {
    const known = this.textures.get(key);
    if (known) return known;
    const { g, frame } = draw();
    const texture = this.renderer.generateTexture({ target: g, frame, resolution: 2, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }
}

function near(a: Vec2, b: Vec2): boolean {
  return Math.abs(a.x - b.x) <= SAME_POINT_M && Math.abs(a.y - b.y) <= SAME_POINT_M;
}
