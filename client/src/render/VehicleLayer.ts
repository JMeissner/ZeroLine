import { Container, type Renderer, Sprite, type Texture } from 'pixi.js';
import { sideOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import type { AgentPicture } from './agentPicture';
import { dotLook } from './dots';
import type { Frame, Layer } from './Layer';
import type { HullLook, TurretLook } from './unitLooks';

import { hullArt, TURRET_PIVOT_PX, turretArt } from './unitArt';
import { vehiclePose } from './vehicles';

/** Which turret texture a look needs: its shape and barrel length. */
const turretKey = (look: TurretLook): string => `${look.shape}:${look.barrel}`;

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
 * as a dot does. The placeholder textures (`unitArt.ts`) are drawn the first time they're
 * needed, one per hull look; real art later replaces them, not the code.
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
      d.turret.anchor.set(TURRET_PIVOT_PX / d.turret.texture.width, 0.5);
    }
    if (d.hullLook !== hull) {
      d.hullLook = hull;
      d.hull.texture = this.hullTexture(hull);
    }
    return d;
  }

  private hullTexture(look: HullLook): Texture {
    const cached = this.hulls.get(look);
    if (cached) return cached;
    const { g, frame } = hullArt(look);
    const texture = this.renderer.generateTexture({ target: g, frame });
    g.destroy();
    this.hulls.set(look, texture);
    return texture;
  }

  private turretTexture(look: TurretLook): Texture {
    const key = turretKey(look);
    const cached = this.turrets.get(key);
    if (cached) return cached;
    const { g, frame } = turretArt(look);
    const texture = this.renderer.generateTexture({ target: g, frame });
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
