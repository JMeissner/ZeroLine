import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import type { Catalog, TickEvents } from '../bridge/protocol';
import type { Layer } from './Layer';
import { WRECK_TINT } from './palette';
import { type HullLook, lookOf } from './unitLooks';
import { HULL_PX } from './vehicles';
import { MAX_WRECKS, wrecksOf } from './wrecks';

const MARGIN_PX = 2;
/** The wreck's greys, which its side's muted tint colors: the hull, the soot on it, the
 * turret knocked askew, its outline, the barrel. */
const HULL = 0xb4aea8;
const SOOT = 0x4a4644;
const TURRET = 0x8c8680;
const EDGE = 0x2e2c2a;
const BARREL = 0x161616;

/**
 * What a destroyed vehicle leaves: a burnt-out hull where it died, turned the way it faced
 * (the `killed` event's heading), its turret knocked askew, in its side's muted color. It
 * stays for the rest of the battle (the oldest go past `MAX_WRECKS`), under the living
 * troops, and a restart starts the layer fresh. The texture is generated per hull look,
 * like the vehicles'.
 */
export class WreckLayer implements Layer {
  readonly container = new Container();
  private readonly textures = new Map<HullLook, Texture>();

  constructor(
    private readonly renderer: Renderer,
    private readonly catalog: Catalog,
  ) {}

  /** The steps behind a snapshot: a vehicle that died leaves a wreck. */
  addEvents(events: readonly TickEvents[]): void {
    for (const w of wrecksOf(events, this.catalog.units)) {
      const unit = this.catalog.units[w.unit];
      const look = lookOf(unit?.id);
      if (!unit || look.kind !== 'vehicle') continue;
      const sprite = new Sprite(this.texture(look.hull));
      sprite.anchor.set(0.5);
      sprite.position.set(w.at.x, w.at.y);
      sprite.rotation = w.heading;
      sprite.scale.set((2 * unit.radius) / HULL_PX);
      sprite.tint = WRECK_TINT[w.side];
      this.container.addChild(sprite);
    }
    while (this.container.children.length > MAX_WRECKS) this.container.children[0]?.destroy();
  }

  /** Nothing moves: the sprites are placed when the events come. */
  update(): void {}

  destroy(): void {
    this.container.destroy({ children: true });
    for (const t of this.textures.values()) t.destroy(true);
  }

  /** A hull in the vehicle's outline, sooted, with its turret off-center and its barrel
   * askew; front (+x) as the vehicle's. */
  private texture(look: HullLook): Texture {
    const cached = this.textures.get(look);
    if (cached) return cached;
    const w = HULL_PX * look.width;
    const m = MARGIN_PX;
    const ring = w * 0.31;
    const turret = { x: m + HULL_PX * 0.42, y: m + w * 0.42 };
    const askew = 0.6;
    const tip = { x: turret.x + Math.cos(askew) * ring * 2.2, y: turret.y + Math.sin(askew) * ring * 2.2 };
    const g = new Graphics()
      .roundRect(m, m, HULL_PX, w, w * 0.18)
      .fill(HULL)
      .circle(m + HULL_PX * 0.55, m + w * 0.5, w * 0.42)
      .fill({ color: SOOT, alpha: 0.85 })
      .circle(m + HULL_PX * 0.22, m + w * 0.62, w * 0.22)
      .fill({ color: SOOT, alpha: 0.7 })
      .roundRect(m, m, HULL_PX, w, w * 0.18)
      .stroke({ width: 2.5, color: EDGE })
      .circle(turret.x, turret.y, ring)
      .fill(TURRET)
      .stroke({ width: 2, color: EDGE })
      .moveTo(turret.x, turret.y)
      .lineTo(tip.x, tip.y)
      .stroke({ width: 0.28 * ring, color: BARREL });
    const frame = new Rectangle(0, 0, HULL_PX + 2 * m, w + 2 * m);
    const texture = this.renderer.generateTexture({ target: g, frame });
    g.destroy();
    this.textures.set(look, texture);
    return texture;
  }
}
