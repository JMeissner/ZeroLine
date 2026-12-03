import { BufferImageSource, Container, Sprite, Texture } from 'pixi.js';
import type { SightGridInfo } from '../bridge/protocol';
import type { Frame, Layer } from './Layer';
import { FogVeil, TEXELS_PER_CELL } from './fogVeil';

/**
 * The viewer's fog: a dark veil where the viewer doesn't see, painted smooth from the sight
 * grid (`FogVeil`) and drawn with linear filtering. Repainted only when the fog changes;
 * hidden for the `all` view.
 */
export class FogLayer implements Layer {
  readonly container = new Container();
  private readonly veil: FogVeil;
  private readonly source: BufferImageSource;
  private readonly sprite: Sprite;
  private shown: Uint32Array | undefined;

  constructor(grid: SightGridInfo) {
    this.veil = new FogVeil(grid);
    this.source = new BufferImageSource({
      resource: this.veil.pixels,
      width: this.veil.width,
      height: this.veil.height,
      format: 'rgba8unorm',
      scaleMode: 'linear',
      // `FogVeil` paints premultiplied colors already.
      alphaMode: 'premultiplied-alpha',
    });
    this.sprite = new Sprite(new Texture({ source: this.source }));
    this.sprite.scale.set(grid.cellSize / TEXELS_PER_CELL);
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
    this.veil.paint(snapshot.fog);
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
