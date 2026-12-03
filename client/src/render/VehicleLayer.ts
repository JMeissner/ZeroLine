import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import { sideOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import type { AgentPicture } from './agentPicture';
import { dotLook } from './dots';
import type { Frame, Layer } from './Layer';
import type { HullLook } from './unitLooks';
import { BARREL_RINGS, HULL_PX, TURRET_RING_PX, vehiclePose } from './vehicles';

/** The outline drawn round the placeholder hull and turret: grey, so the side's tint
 * darkens it into an edge. */
const EDGE = 0x5a5a5a;
/** The hull's front band: a lighter grey, tinted into a darker shade of the side. */
const FRONT_BAND = 0xa8a8a8;
/** The barrel: black, which the side's tint leaves black. */
const BARREL = 0x161616;
const MARGIN_PX = 2;

/** One vehicle's sprites: the hull, and the turret over it. */
type Drawn = { root: Container; hull: Sprite; turret: Sprite; hullLook: HullLook | undefined };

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
  /** One turret texture for every turret look (the look only places and sizes it). */
  private turret: Texture | undefined;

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
      const d = this.vehicle(n, hull);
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
  private vehicle(n: number, hull: HullLook): Drawn {
    let d = this.drawn[n];
    if (!d) {
      const root = new Container();
      const parts = { hull: new Sprite(), turret: new Sprite(this.turretTexture()) };
      parts.hull.anchor.set(0.5);
      // The ring's center is the pivot.
      parts.turret.anchor.set((MARGIN_PX + TURRET_RING_PX) / parts.turret.texture.width, 0.5);
      root.addChild(parts.hull, parts.turret);
      this.container.addChild(root);
      d = { root, ...parts, hullLook: undefined };
      this.drawn.push(d);
    }
    if (d.hullLook !== hull) {
      d.hullLook = hull;
      d.hull.texture = this.hullTexture(hull);
    }
    return d;
  }

  /** A rounded box, with a darker band at the front (+x), so the direction reads even
   * without a turret. */
  private hullTexture(look: HullLook): Texture {
    const cached = this.hulls.get(look);
    if (cached) return cached;
    const w = HULL_PX * look.width;
    const g = new Graphics()
      .roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
      .fill(0xffffff)
      .rect(MARGIN_PX + HULL_PX * 0.8, MARGIN_PX + 2, HULL_PX * 0.13, w - 4)
      .fill(FRONT_BAND)
      .roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
      .stroke({ width: 2.5, color: EDGE });
    const frame = new Rectangle(0, 0, HULL_PX + 2 * MARGIN_PX, w + 2 * MARGIN_PX);
    const texture = this.renderer.generateTexture({ target: g, frame });
    g.destroy();
    this.hulls.set(look, texture);
    return texture;
  }

  /** A ring with a thin black barrel along +x from its center, the ring's center
   * `MARGIN_PX + TURRET_RING_PX` from the left and in the middle. */
  private turretTexture(): Texture {
    if (this.turret) return this.turret;
    const r = TURRET_RING_PX;
    const c = MARGIN_PX + r;
    const barrel = BARREL_RINGS * r;
    const g = new Graphics()
      .circle(c, c, r)
      .fill(0xffffff)
      .stroke({ width: 2.5, color: EDGE })
      .rect(c, c - 0.14 * r, barrel, 0.28 * r)
      .fill(BARREL);
    this.turret = this.renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, c + barrel + MARGIN_PX, 2 * c) });
    g.destroy();
    return this.turret;
  }

  destroy(): void {
    this.container.destroy({ children: true });
    for (const t of this.hulls.values()) t.destroy(true);
    this.turret?.destroy(true);
  }
}
