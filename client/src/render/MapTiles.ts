import { Container, Matrix, RenderTexture, type Renderer, Sprite } from 'pixi.js';
import type { Rect, Size } from './camera';
import { baseLevel, levelFor, levelScale, type Tile, TILE_PX, tileKey, tileRect, tilesIn } from './tiles';

/** The most tiles drawn in one frame. */
const TILES_PER_FRAME = 4;
/** Tiles kept besides the base level's: past this, those out of view go, least recently
 * shown first. 1 MB each. */
const KEPT_TILES = 128;
const CLEAR: [number, number, number, number] = [0, 0, 0, 0];
/** A tile shown at half its size or more reads its first two mip levels. */
const MIP_LEVELS = Math.log2(TILE_PX) + 1;

type Drawn = { tile: Tile; texture: RenderTexture; sprite: Sprite; stale: boolean; shownAt: number };

/**
 * The map's drawing as cached textures (see `tiles.ts`): each tile is drawn once,
 * antialiased, and shown as a plain sprite (mipmapped), so a frame doesn't draw the vector
 * map again.
 * The base level (the whole map in a few tiles) is drawn at once and shows under the others
 * while they're drawn, a few per frame, nearest the middle of the view first. While the
 * level changes, the tiles of the one before stay too. A tile under a change (`invalidate`)
 * keeps showing until it's drawn again.
 */
export class MapTiles {
  readonly container = new Container({ isRenderGroup: true });
  private readonly drawn = new Map<string, Drawn>();
  /** Multisampled; each tile is drawn here, then copied into its own plain texture. */
  private readonly scratch = RenderTexture.create({ width: TILE_PX, height: TILE_PX, resolution: 1, antialias: true });
  private readonly copy = new Container();
  private readonly base: number;
  private readonly baseTiles: Tile[];
  private frame = 0;
  private level: number;
  private previous: number | undefined;
  private shown = '';

  constructor(
    private readonly renderer: Renderer,
    /** The vector drawing, in meters; not on the stage. */
    private readonly source: Container,
    private readonly bounds: Size,
  ) {
    this.copy.addChild(new Sprite(this.scratch));
    this.base = baseLevel(bounds);
    this.level = this.base;
    this.baseTiles = tilesIn(this.base, { x: 0, y: 0, ...bounds }, bounds);
    for (const tile of this.baseTiles) this.draw(tile);
  }

  /** Draws the tiles over `area` (m) again: a building fell, or stands again. */
  invalidate(area: Rect): void {
    for (const d of this.drawn.values()) if (overlaps(tileRect(d.tile), area)) d.stale = true;
  }

  /** Shows what `view` (m) needs at `pxPerM` device px per meter, drawing what's missing. */
  update(view: Rect, pxPerM: number): void {
    this.frame += 1;
    const level = Math.max(this.base, levelFor(pxPerM));
    if (level !== this.level) {
      this.previous = this.level;
      this.level = level;
    }
    const wanted = tilesIn(level, view, this.bounds);
    let budget = TILES_PER_FRAME;
    for (const tile of [...this.baseTiles, ...wanted]) {
      if (budget === 0) break;
      const d = this.drawn.get(tileKey(tile));
      if (d && !d.stale) continue;
      this.draw(tile);
      budget -= 1;
    }
    const ready = (tiles: Tile[]) => tiles.flatMap((t) => this.drawn.get(tileKey(t)) ?? []);
    const current = ready(wanted);
    const layers =
      current.length === wanted.length
        ? current
        : [
            ...ready(tilesIn(this.base, view, this.bounds)),
            ...(this.previous !== undefined && this.previous !== this.base ? ready(tilesIn(this.previous, view, this.bounds)) : []),
            ...current,
          ];
    for (const d of layers) d.shownAt = this.frame;
    const keys = layers.map((d) => tileKey(d.tile)).join(' ');
    if (keys !== this.shown) {
      this.shown = keys;
      this.container.removeChildren();
      if (layers.length > 0) this.container.addChild(...new Set(layers.map((d) => d.sprite)));
    }
    this.evict();
  }

  destroy(): void {
    for (const d of this.drawn.values()) d.texture.destroy(true);
    this.drawn.clear();
    this.container.destroy({ children: true });
    this.copy.destroy({ children: true });
    this.scratch.destroy(true);
  }

  private draw(tile: Tile): void {
    const scale = levelScale(tile.level);
    const area = tileRect(tile);
    const transform = new Matrix(scale, 0, 0, scale, -area.x * scale, -area.y * scale);
    this.renderer.render({ container: this.source, target: this.scratch, clear: true, clearColor: CLEAR, transform });
    const key = tileKey(tile);
    let d = this.drawn.get(key);
    if (!d) {
      const texture = RenderTexture.create({
        width: TILE_PX,
        height: TILE_PX,
        resolution: 1,
        autoGenerateMipmaps: true,
        mipLevelCount: MIP_LEVELS,
        mipmapFilter: 'linear',
      });
      const sprite = new Sprite(texture);
      sprite.position.set(area.x, area.y);
      sprite.scale.set(1 / scale);
      d = { tile, texture, sprite, stale: false, shownAt: this.frame };
      this.drawn.set(key, d);
    }
    this.renderer.render({ container: this.copy, target: d.texture, clear: true, clearColor: CLEAR });
    // Shrunk to as little as half, the thinnest lines stay even.
    d.texture.source.updateMipmaps();
    d.stale = false;
  }

  /** Past `KEPT_TILES`, drops the tiles not shown this frame, least recently shown first. */
  private evict(): void {
    const spare = [...this.drawn.values()].filter((d) => d.tile.level !== this.base && d.shownAt < this.frame);
    let over = this.drawn.size - this.baseTiles.length - KEPT_TILES;
    if (over <= 0) return;
    spare.sort((a, b) => a.shownAt - b.shownAt);
    for (const d of spare) {
      if (over <= 0) break;
      this.drawn.delete(tileKey(d.tile));
      d.texture.destroy(true);
      d.sprite.destroy();
      over -= 1;
    }
  }
}

function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}
