import { BufferImageSource, Container, Sprite, Texture } from 'pixi.js';
import type { SightGridInfo } from '../bridge/protocol';
import { fogVisible, type Snapshot } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { FOG, FOG_ALPHA } from './palette';

/**
 * The viewer's fog: one texel per sight cell, a dark veil where the viewer doesn't see,
 * drawn with linear filtering so its edges are soft. Re-uploaded only when the fog
 * changes; hidden for the `all` view.
 */
export class FogLayer implements Layer {
  readonly container = new Container();
  private readonly pixels: Uint8Array;
  private readonly source: BufferImageSource;
  private readonly sprite: Sprite;
  private shown: Uint32Array | undefined;

  constructor(private readonly grid: SightGridInfo) {
    this.pixels = new Uint8Array(grid.width * grid.height * 4);
    this.source = new BufferImageSource({
      resource: this.pixels,
      width: grid.width,
      height: grid.height,
      format: 'rgba8unorm',
      scaleMode: 'linear',
      // `fogPixels` writes premultiplied colors already.
      alphaMode: 'premultiplied-alpha',
    });
    this.sprite = new Sprite(new Texture({ source: this.source }));
    this.sprite.scale.set(grid.cellSize);
    this.sprite.visible = false;
    this.container.addChild(this.sprite);
  }

  update({ snapshot }: Frame): void {
    if (!snapshot) return;
    if (snapshot.viewer === 'all') {
      this.sprite.visible = false;
      this.shown = undefined;
      return;
    }
    this.sprite.visible = true;
    if (this.shown && sameWords(this.shown, snapshot.fog)) return;
    this.shown = snapshot.fog.slice();
    fogPixels(snapshot, this.grid, this.pixels);
    this.source.update();
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}

function sameWords(a: Uint32Array, b: Uint32Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** Writes the veil into `out`: premultiplied RGBA, opaque-ish where hidden, clear where seen. */
export function fogPixels(snapshot: Pick<Snapshot, 'fog'>, grid: SightGridInfo, out: Uint8Array): void {
  const a = Math.round(FOG_ALPHA * 255);
  const r = Math.round(((FOG >> 16) & 0xff) * FOG_ALPHA);
  const g = Math.round(((FOG >> 8) & 0xff) * FOG_ALPHA);
  const b = Math.round((FOG & 0xff) * FOG_ALPHA);
  for (let y = 0; y < grid.height; y++) {
    for (let x = 0; x < grid.width; x++) {
      const i = 4 * (y * grid.width + x);
      const hidden = !fogVisible(snapshot.fog, grid.width, x, y);
      out[i] = hidden ? r : 0;
      out[i + 1] = hidden ? g : 0;
      out[i + 2] = hidden ? b : 0;
      out[i + 3] = hidden ? a : 0;
    }
  }
}
