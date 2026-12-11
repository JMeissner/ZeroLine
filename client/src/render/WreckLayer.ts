import { Container, Graphics, Rectangle, type Renderer, Sprite, type Texture } from 'pixi.js';
import type { Catalog, TickEvents } from '../bridge/protocol';
import { aircraftLook } from './aircraft';
import { crashArt, type CrashLook, crashLookOf, crashVariant } from './crashArt';
import type { Layer } from './Layer';
import { WRECK_TINT } from './palette';
import { type HullLook, lookOf } from './unitLooks';
import { HULL_PX } from './vehicles';
import { CRASH_M, crashesOf, MAX_WRECKS, wrecksOf } from './wrecks';

/** A crashed aircraft's texture, px long. */
const CRASH_PX = 64;
/** A crash wreck's greys: burnt metal, and the scorch it lies in. */
const BURNT = 0x5e5854;
/** Its darkest parts: a wheel, a burnt shard. */
const CHARRED = 0x26221f;
const CRASH_SCORCH = 0x24201e;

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
  /** By hull look (a vehicle's), or `crash:<look>` (an aircraft's). */
  private readonly textures = new Map<HullLook | string, Texture>();

  constructor(
    private readonly renderer: Renderer,
    private readonly catalog: Catalog,
  ) {}

  /** The steps behind a snapshot: a vehicle that died leaves a wreck, and so does an
   * aircraft that crashed (burnt, broken apart, in a scorch, the way it was flying; a missile
   * leaves none). */
  addEvents(events: readonly TickEvents[]): void {
    for (const c of crashesOf(events)) {
      const look = aircraftLook(this.catalog.aircraft[c.aircraft]?.id);
      const wreck = crashLookOf(look);
      if (wreck === undefined) continue;
      const sprite = new Sprite(this.crashTexture(wreck, crashVariant(c.at)));
      sprite.anchor.set(0.5);
      sprite.position.set(c.at.x, c.at.y);
      sprite.rotation = c.heading;
      sprite.scale.set(CRASH_M[look] / CRASH_PX);
      sprite.tint = WRECK_TINT[c.side];
      this.container.addChild(sprite);
    }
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

  /** A crashed aircraft: a scorch on the ground, and its broken airframe burnt in it, laid
   * out as `variant` has it (one texture per look and variant). */
  private crashTexture(look: CrashLook, variant: number): Texture {
    const key = `crash:${look}:${variant}`;
    const cached = this.textures.get(key);
    if (cached) return cached;
    const art = crashArt(look, variant, CRASH_PX, BURNT, CHARRED);
    const scorch = new Graphics().ellipse(CRASH_PX / 2, CRASH_PX / 2, CRASH_PX * 0.55, CRASH_PX * 0.45).fill({ color: CRASH_SCORCH, alpha: 0.55 });
    const g = new Graphics();
    g.addChild(scorch, art.g);
    const texture = this.renderer.generateTexture({ target: g, frame: new Rectangle(-CRASH_PX * 0.1, -CRASH_PX * 0.1, CRASH_PX * 1.2, CRASH_PX * 1.2) });
    g.destroy({ children: true });
    this.textures.set(key, texture);
    return texture;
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
