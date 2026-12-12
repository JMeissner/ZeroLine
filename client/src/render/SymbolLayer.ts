import { Container, Graphics, GraphicsPath, Matrix, Rectangle, type Renderer, Sprite, Text, type Texture } from 'pixi.js';
import type { Catalog } from '../bridge/protocol';
import { sameRef, type Side, type Snapshot } from '../bridge/snapshot';
import { ASSET_MARKS, type Echelon, ECHELON_MARKS, ENEMY_MARK, FRAME, HEADQUARTERS, HQ_STAFF, markOf, movementOf, SYMBOL_BOX } from '../content/unitSymbols';
import type { Frame, Layer } from './Layer';
import { INK, LABEL_HALO, SYMBOL_EDGE, SYMBOL_FILL, SYMBOL_SELECTED_EDGE, SYMBOL_SELECTED_FILL } from './palette';
import { ECHELON_DOTS_MAX, ECHELON_H, echelonOf, SYMBOL_H, SYMBOL_W, symbolAlpha, symbolStacks } from './symbols';
import { flagSide } from './territory';

/** Textures are drawn this many times sharper than their screen size. */
const RESOLUTION = 3;
const COUNT_PX = 10;
/** The symbol inside its box: the 24 × 16 drawing scaled to the box's width. */
const DRAW_SCALE = SYMBOL_W / SYMBOL_BOX.width;

/**
 * Map symbols when zoomed out (`symbols.ts`): a NATO symbol per unit type in each stack,
 * the same size on screen at every zoom, fading in below 4.4 px/m. Above each frame, its
 * echelon (APP-6), in ink for both sides: a dot per squad up to three, then bars; a type
 * with more than three squads there shows its count at the frame's right too. A selected
 * squad's symbol is darker.
 * Textures (one per unit, side, frame, echelon and selection) are drawn from the shared table
 * (`content/unitSymbols.ts`) when first needed; sprites and labels are pooled. `drawn`
 * counts the squads' symbols drawn (the canvas's `data-symbols`). The ability buildings
 * (artillery, drone station, air control post) show theirs too, on their middles, so they're
 * found on a zoomed-out map; a selected one's is darker.
 */
export class SymbolLayer implements Layer {
  readonly container = new Container();
  /** How many symbols the last frame drew. */
  drawn = 0;
  private readonly sprites: Sprite[] = [];
  private readonly counts: Text[] = [];
  private readonly textures = new Map<string, Texture>();

  constructor(
    private readonly renderer: Renderer,
    private readonly catalog: Catalog,
    /** The map's cell size, m: where the buildings stand. */
    private readonly cellSize: number,
  ) {}

  update({ snapshot, camera, marks }: Frame): void {
    const alpha = snapshot ? symbolAlpha(camera.zoom) : 0;
    this.container.visible = alpha > 0;
    this.container.alpha = alpha;
    let n = 0;
    let c = 0;
    let squads = 0;
    if (snapshot && alpha > 0) {
      const px = 1 / camera.zoom;
      // The buildings' under the squads', which are what clicks pick.
      n = this.assets(snapshot, px, marks.structure);
      squads = n;
      for (const stack of symbolStacks(snapshot.squads, camera.zoom, snapshot.viewer)) {
        for (const entry of stack.entries) {
          const selected = entry.squads.some((r) => marks.squads.some((m) => sameRef(r, m)));
          const sprite = this.sprite(n++);
          sprite.texture = this.texture(entry.unit, entry.side, stack.own, echelonOf(entry.squads.length), selected);
          sprite.anchor.set(0);
          sprite.position.set(stack.anchor.x + entry.box.dx * px, stack.anchor.y + (entry.box.dy - ECHELON_H) * px);
          sprite.scale.set(px);
          if (entry.squads.length > ECHELON_DOTS_MAX) {
            const label = this.count(c++);
            label.text = String(entry.squads.length);
            label.position.set(stack.anchor.x + (entry.box.dx + SYMBOL_W + 2) * px, stack.anchor.y + (entry.box.dy + SYMBOL_H / 2) * px);
            label.scale.set(px);
          }
        }
      }
    }
    this.drawn = n - squads;
    this.sprites.forEach((s, i) => (s.visible = i < n));
    this.counts.forEach((t, i) => (t.visible = i < c));
  }

  /** Each standing ability building's symbol, centered on it, as the first sprites; how
   * many. */
  private assets(snapshot: Snapshot, px: number, selected: Frame['marks']['structure']): number {
    const own = flagSide(snapshot.viewer);
    const cs = this.cellSize;
    let n = 0;
    for (const s of snapshot.structures) {
      const id = this.catalog.structures[s.def]?.id;
      if (id === undefined || ASSET_MARKS[id] === undefined || s.built < s.area.width * s.area.height) continue;
      const sprite = this.sprite(n++);
      sprite.texture = this.assetTexture(id, s.side, s.side === own, sameRef(s.ref, selected));
      // On the frame's middle: a headquarters' staff hangs below it.
      sprite.anchor.set(0.5, SYMBOL_H / 2 / sprite.texture.height);
      sprite.position.set((s.area.x + s.area.width / 2) * cs, (s.area.y + s.area.height / 2) * cs);
      sprite.scale.set(px);
    }
    return n;
  }

  destroy(): void {
    this.container.destroy({ children: true });
    for (const t of this.textures.values()) t.destroy(true);
  }

  /** A building's symbol: its frame (own or enemy) as a unit's, its mark filled. */
  private assetTexture(id: string, side: Side, own: boolean, selected: boolean): Texture {
    const key = `asset:${id}:${side}:${own ? 'own' : 'enemy'}:${selected ? 1 : 0}`;
    const cached = this.textures.get(key);
    if (cached) return cached;
    const mark = new GraphicsPath(ASSET_MARKS[id] ?? '');
    const fill = (selected ? SYMBOL_SELECTED_FILL : SYMBOL_FILL)[side];
    const edge = (selected ? SYMBOL_SELECTED_EDGE : SYMBOL_EDGE)[side];
    // As `texture` draws a unit's, its matrices written out (see there).
    const g = new Graphics();
    const dy = (SYMBOL_H - SYMBOL_BOX.height * DRAW_SCALE) / 2;
    const staff = HEADQUARTERS.has(id) ? HQ_STAFF * DRAW_SCALE : 0;
    if (staff > 0) {
      const x = own ? DRAW_SCALE : SYMBOL_W / 2;
      const y = dy + (own ? 15 : 15.2) * DRAW_SCALE;
      g.moveTo(x, y).lineTo(x, y + staff).stroke({ width: 1.5 * DRAW_SCALE, color: edge });
    }
    g.setTransform(new Matrix(DRAW_SCALE, 0, 0, DRAW_SCALE, 0, dy));
    g.path(new GraphicsPath(own ? FRAME.own : FRAME.enemy)).fill(fill).stroke({ width: 1.5 * DRAW_SCALE, color: edge, join: 'miter' });
    if (own) {
      g.path(mark).fill(edge);
    } else {
      const s = DRAW_SCALE * ENEMY_MARK.scale;
      g.setTransform(new Matrix(s, 0, 0, s, ENEMY_MARK.x * DRAW_SCALE, dy + ENEMY_MARK.y * DRAW_SCALE));
      g.path(mark).fill(edge);
    }
    const texture = this.renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, SYMBOL_W, SYMBOL_H + staff), resolution: RESOLUTION, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }

  private sprite(i: number): Sprite {
    let sprite = this.sprites[i];
    if (!sprite) {
      sprite = new Sprite();
      this.sprites.push(sprite);
      this.container.addChild(sprite);
    }
    return sprite;
  }

  private count(i: number): Text {
    let label = this.counts[i];
    if (!label) {
      label = new Text({
        text: '',
        anchor: { x: 0, y: 0.5 },
        style: { fontFamily: 'system-ui, sans-serif', fontSize: COUNT_PX, fontWeight: '600', fill: INK, stroke: { color: LABEL_HALO, width: 3, join: 'round' } },
      });
      this.counts.push(label);
      this.container.addChild(label);
    }
    return label;
  }

  /** The symbol of `unit` for `side`, in its own frame or the enemy's, under `echelon`'s
   * marks, selected or not: drawn once, `SYMBOL_W × (ECHELON_H + SYMBOL_H)` px, the frame's
   * box at the bottom. */
  private texture(unit: number, side: Side, own: boolean, echelon: Echelon, selected: boolean): Texture {
    const key = `${unit}:${side}:${own ? 'own' : 'enemy'}:${echelon}:${selected ? 1 : 0}`;
    const cached = this.textures.get(key);
    if (cached) return cached;
    const def = this.catalog.units[unit];
    const mark = new GraphicsPath(markOf(def?.id, movementOf(def, this.catalog.movementClasses)));
    const fill = (selected ? SYMBOL_SELECTED_FILL : SYMBOL_FILL)[side];
    const edge = (selected ? SYMBOL_SELECTED_EDGE : SYMBOL_EDGE)[side];
    // As the SVG in `UnitSymbol` draws it. Pixi's `translateTransform`/`scaleTransform`
    // compose the other way round from SVG's (each applies after the ones before), and a
    // context transform doesn't scale stroke widths: so the matrices are written out, and
    // the widths scaled by hand.
    const g = new Graphics();
    const dy = ECHELON_H + (SYMBOL_H - SYMBOL_BOX.height * DRAW_SCALE) / 2;
    g.setTransform(new Matrix(DRAW_SCALE, 0, 0, DRAW_SCALE, 0, dy));
    // In ink for both sides, on a light halo, so the marks read apart from the soldiers' dots
    // under them.
    const echelonMarks = new GraphicsPath(ECHELON_MARKS[echelon]);
    g.path(echelonMarks).stroke({ width: 2, color: LABEL_HALO, join: 'round' });
    g.path(echelonMarks).fill(INK);
    g.path(new GraphicsPath(own ? FRAME.own : FRAME.enemy)).fill(fill).stroke({ width: 1.5 * DRAW_SCALE, color: edge, join: 'miter' });
    if (own) {
      g.path(mark).stroke({ width: 1.3 * DRAW_SCALE, color: edge });
    } else {
      const s = DRAW_SCALE * ENEMY_MARK.scale;
      g.setTransform(new Matrix(s, 0, 0, s, ENEMY_MARK.x * DRAW_SCALE, dy + ENEMY_MARK.y * DRAW_SCALE));
      g.path(mark).stroke({ width: 2.6 * s, color: edge });
    }
    const texture = this.renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, SYMBOL_W, ECHELON_H + SYMBOL_H), resolution: RESOLUTION, antialias: true });
    g.destroy();
    this.textures.set(key, texture);
    return texture;
  }
}
