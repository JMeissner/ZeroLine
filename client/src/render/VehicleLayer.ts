import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import { sideOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import type { AgentPicture } from './agentPicture';
import { dotLook } from './dots';
import type { Frame, Layer } from './Layer';
import type { HullLook, TurretLook } from './unitLooks';

/** Which turret texture a look needs: its shape and barrel length. */
const turretKey = (look: TurretLook): string => `${look.shape}:${look.barrel}`;
import { HULL_PX, TURRET_RING_PX, vehiclePose } from './vehicles';

/** The outline drawn round the placeholder hull and turret: grey, so the side's tint
 * darkens it into an edge. */
const EDGE = 0x5a5a5a;
/** The hull's front band: a lighter grey, tinted into a darker shade of the side. */
const FRONT_BAND = 0xa8a8a8;
/** The barrel: black, which the side's tint leaves black. */
const BARREL = 0x161616;
/** A wedge turret's outline, in turret radii around its pivot (+x ahead): a flat back, the
 * sides widening to the cheeks, and the angled front plates meeting at a blunt nose. */
const WEDGE = [-1.0, -0.7, 0.25, -0.9, 1.0, -0.22, 1.0, 0.22, 0.25, 0.9, -1.0, 0.7];
const MARGIN_PX = 2;

/** One vehicle's sprites: the hull, and the turret over it. */
type Drawn = {
  root: Container;
  hull: Sprite;
  turret: Sprite;
  hullLook: HullLook | undefined;
  /** The turret texture it has (`turretKey`). */
  turretKey: string | undefined;
};

/**
 * Every agent whose unit's look is a `vehicle`: a hull at its interpolated position, turned
 * by its heading, and a turret on it turned by its bearing (toward its target, else ahead).
 * Both are tinted like a dot (side, visual state, selected), so a routing vehicle washes out
 * as a dot does. The placeholder textures are drawn the first time they're needed, one per
 * hull look; real art later replaces them, not the code.
 */
export class VehicleLayer implements Layer {
  readonly container = new Container();
  private readonly drawn: Drawn[] = [];
  private readonly hulls = new Map<HullLook, Texture>();
  /** One turret texture per shape and barrel length (the rest of the look only places and
   * sizes it), by `turretKey`. */
  private readonly turrets = new Map<string, Texture>();

  constructor(
    private readonly renderer: Renderer,
    private readonly picture: AgentPicture,
  ) {}

  update({ snapshot, alpha, marks }: Frame): void {
    if (!snapshot) return;
    const { picture } = this;
    picture.update(snapshot, alpha);
    const { positions } = picture;
    const { words } = snapshot;
    const { stride, style, facing } = snapshot.fields;
    const selectedSlot = marks.squad ? marks.squad.index & 0xffff : -1;
    let n = 0;
    for (let i = 0; i < snapshot.agentCount; i++) {
      const packed = words[i * stride + style] ?? 0;
      const slot = squadSlotOf(packed);
      const body = picture.body(slot);
      if (body.look.kind !== 'vehicle') continue;
      const { hull, turret } = body.look;
      const d = this.vehicle(n, hull, turret);
      const pose = vehiclePose(words[i * stride + facing] ?? 0, body.radius, hull, turret);
      const tint = dotLook(sideOf(packed), visualOf(packed), slot === selectedSlot).tint;
      d.root.position.set(positions[2 * i] ?? 0, positions[2 * i + 1] ?? 0);
      d.hull.rotation = pose.hull.rotation;
      d.hull.scale.set(pose.hull.scale);
      d.hull.tint = tint;
      d.turret.visible = pose.turret !== undefined;
      if (pose.turret) {
        d.turret.position.set(pose.turret.x, pose.turret.y);
        d.turret.rotation = pose.turret.rotation;
        d.turret.scale.set(pose.turret.scale);
        d.turret.tint = tint;
      }
      n++;
    }
    for (const d of this.drawn.splice(n)) d.root.destroy({ children: true });
  }

  /** The `n`th vehicle's sprites, in this look (made, or re-textured, as needed). */
  private vehicle(n: number, hull: HullLook, turret: TurretLook | undefined): Drawn {
    let d = this.drawn[n];
    if (!d) {
      const root = new Container();
      const parts = { hull: new Sprite(), turret: new Sprite() };
      parts.hull.anchor.set(0.5);
      root.addChild(parts.hull, parts.turret);
      this.container.addChild(root);
      d = { root, ...parts, hullLook: undefined, turretKey: undefined };
      this.drawn.push(d);
    }
    if (turret && d.turretKey !== turretKey(turret)) {
      d.turretKey = turretKey(turret);
      d.turret.texture = this.turretTexture(turret);
      // The ring's center is the pivot.
      d.turret.anchor.set((MARGIN_PX + TURRET_RING_PX) / d.turret.texture.width, 0.5);
    }
    if (d.hullLook !== hull) {
      d.hullLook = hull;
      d.hull.texture = this.hullTexture(hull);
    }
    return d;
  }

  /** A rounded box with a darker band at the front (+x), so the direction reads even
   * without a turret; a tank's: a body with a chamfered nose, a darker glacis plate at the
   * front and the engine deck's grille at the back; or a gun's carriage: two wheels on an
   * axle ahead of the middle, and its trail legs spread behind to their spades. */
  private hullTexture(look: HullLook): Texture {
    const cached = this.hulls.get(look);
    if (cached) return cached;
    const w = HULL_PX * look.width;
    const g = new Graphics();
    if (look.kind === 'trail') {
      const axle = MARGIN_PX + HULL_PX * 0.62;
      const [top, bottom, mid] = [MARGIN_PX + 1, MARGIN_PX + w - 1, MARGIN_PX + w / 2];
      const back = MARGIN_PX + 2;
      const legs = [
        [axle, mid - 3, back, top + 2],
        [axle, mid + 3, back, bottom - 2],
      ];
      for (const [x0, y0, x1, y1] of legs) {
        g.moveTo(x0 ?? 0, y0 ?? 0).lineTo(x1 ?? 0, y1 ?? 0).stroke({ width: 5, color: EDGE, cap: 'round' });
        g.moveTo(x0 ?? 0, y0 ?? 0).lineTo(x1 ?? 0, y1 ?? 0).stroke({ width: 3, color: 0xffffff, cap: 'round' });
      }
      g.rect(axle - 2, top + 6, 4, w - 14).fill(EDGE);
      for (const y of [top, bottom - 9]) g.roundRect(axle - 7, y, 14, 9, 3).fill(0xffffff).stroke({ width: 2, color: EDGE });
    } else if (look.kind === 'box') {
      g.roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
        .fill(0xffffff)
        .rect(MARGIN_PX + HULL_PX * 0.8, MARGIN_PX + 2, HULL_PX * 0.13, w - 4)
        .fill(FRONT_BAND)
        .roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
        .stroke({ width: 2.5, color: EDGE });
    } else {
      const [x0, x1] = [MARGIN_PX + 1, MARGIN_PX + HULL_PX - 1];
      const [top, bottom] = [MARGIN_PX + 1, MARGIN_PX + w - 1];
      const nose = 4;
      const body = [x0 + 2, top, x1 - nose, top, x1, top + nose, x1, bottom - nose, x1 - nose, bottom, x0 + 2, bottom, x0, bottom - 2, x0, top + 2];
      g.poly(body).fill(0xffffff);
      // The glacis plate, at the front.
      g.poly([x1 - nose - HULL_PX * 0.12, top + 2, x1 - nose, top + 2, x1 - 2, top + nose + 1, x1 - 2, bottom - nose - 1, x1 - nose, bottom - 2, x1 - nose - HULL_PX * 0.12, bottom - 2]).fill(FRONT_BAND);
      // The engine deck's grille, at the back.
      for (let i = 0; i < 4; i++) g.rect(x0 + 4 + i * 3, top + 4, 1.2, bottom - top - 8).fill(FRONT_BAND);
      g.poly(body).stroke({ width: 2.5, color: EDGE });
    }
    const frame = new Rectangle(0, 0, HULL_PX + 2 * MARGIN_PX, w + 2 * MARGIN_PX);
    const texture = this.renderer.generateTexture({ target: g, frame });
    g.destroy();
    this.hulls.set(look, texture);
    return texture;
  }

  /** A turret with a black barrel `look.barrel` radii long along +x from its pivot, the
   * pivot `MARGIN_PX + TURRET_RING_PX` from the left and in the middle: a ring, a wedge
   * with a commander's hatch and a fume extractor partway along its gun, or a shield plate
   * bent forward around the gun with a muzzle brake at its end. */
  private turretTexture(look: TurretLook): Texture {
    const key = turretKey(look);
    const cached = this.turrets.get(key);
    if (cached) return cached;
    const r = TURRET_RING_PX;
    const c = MARGIN_PX + r;
    const barrel = look.barrel * r;
    const g = new Graphics();
    if (look.shape === 'ring') {
      g.circle(c, c, r).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
      g.rect(c, c - 0.14 * r, barrel, 0.28 * r).fill(BARREL);
    } else if (look.shape === 'shield') {
      g.rect(c - 0.5 * r, c - 0.12 * r, barrel + 0.5 * r, 0.24 * r).fill(BARREL); // the gun
      g.rect(c + barrel - 0.35 * r, c - 0.2 * r, 0.35 * r, 0.4 * r).fill(BARREL); // its muzzle brake
      // The shield: a plate bent forward at the gun, its wings swept back.
      const [x, nose, thick, wing] = [c + 0.1 * r, 0.3 * r, 0.15 * r, 0.95 * r];
      g.poly([x - thick, c - wing, x + nose - thick, c, x - thick, c + wing, x + thick, c + wing, x + nose + thick, c, x + thick, c - wing])
        .fill(0xffffff)
        .stroke({ width: 2, color: EDGE });
    } else {
      const wedge = WEDGE.map((v) => c + v * r);
      g.poly(wedge).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
      g.circle(c - 0.35 * r, c - 0.38 * r, 0.2 * r).stroke({ width: 1.5, color: EDGE });
      g.rect(c + 0.6 * r, c - 0.12 * r, barrel - 0.6 * r, 0.24 * r).fill(BARREL);
      g.rect(c + 0.6 * r + (barrel - 0.6 * r) * 0.5, c - 0.2 * r, 0.45 * r, 0.4 * r).fill(BARREL);
    }
    const texture = this.renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, c + barrel + MARGIN_PX, 2 * c) });
    g.destroy();
    this.turrets.set(key, texture);
    return texture;
  }

  destroy(): void {
    this.container.destroy({ children: true });
    for (const t of this.hulls.values()) t.destroy(true);
    for (const t of this.turrets.values()) t.destroy(true);
  }
}
