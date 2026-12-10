import { BufferImageSource, Container, Mesh, MeshGeometry, type Renderer, RenderTexture, Shader, Sprite, type TextureSource } from 'pixi.js';
import type { SightGridInfo } from '../bridge/protocol';
import type { Frame, Layer } from './Layer';
import { FOG, FOG_ALPHA } from './palette';
import { blurFragment, hiddenTexels, TEXELS_PER_CELL, VEIL_FRAGMENT, VEIL_VERTEX, veilShape } from './fogVeil';

/**
 * The viewer's fog: a dark veil where the viewer doesn't see, painted smooth by the GPU
 * (`fogVeil.ts`) and drawn as a sprite. When the fog changes, its hidden cells are uploaded
 * (one texel per sight cell), blurred, rows then columns, into a field the size of the grid,
 * and the veil is painted from that field. A frame only draws the sprite. Hidden for the
 * `all` view.
 */
export class FogLayer implements Layer {
  readonly container = new Container();
  private readonly texels: Uint8Array;
  private readonly hidden: BufferImageSource;
  /** The grid blurred along rows, then along both. */
  private readonly across: RenderTexture;
  private readonly field: RenderTexture;
  private readonly painted: RenderTexture;
  /** The two blur passes and the veil's, each a quad over its target. */
  private readonly rows: Pass;
  private readonly columns: Pass;
  private readonly paint: Pass;
  private readonly veil: Sprite;
  private shown: Uint32Array | undefined;

  constructor(
    private readonly renderer: Renderer,
    private readonly grid: SightGridInfo,
  ) {
    const { width, height, cellSize } = grid;
    const shape = veilShape(grid);
    this.texels = new Uint8Array(width * height * 4);
    this.hidden = new BufferImageSource({
      resource: this.texels,
      width,
      height,
      format: 'rgba8unorm',
      scaleMode: 'nearest',
      alphaMode: 'premultiplied-alpha',
    });
    const target = () => RenderTexture.create({ width, height, resolution: 1, scaleMode: 'nearest' });
    this.across = target();
    this.field = target();
    const size = { value: [width, height], type: 'vec2<f32>' } as const;
    this.painted = RenderTexture.create({ width: width * TEXELS_PER_CELL, height: height * TEXELS_PER_CELL, resolution: 1 });
    const blur = (input: TextureSource, step: [number, number]) =>
      pass(width, height, Shader.from({
        gl: { vertex: VEIL_VERTEX, fragment: blurFragment(shape.radius) },
        resources: {
          uInput: input,
          blur: { uSize: size, uStep: { value: step, type: 'vec2<f32>' }, uSigma: { value: shape.sigma, type: 'f32' } },
        },
      }));
    this.rows = blur(this.hidden, [1, 0]);
    this.columns = blur(this.across.source, [0, 1]);
    const fog = [((FOG >> 16) & 0xff) / 255, ((FOG >> 8) & 0xff) / 255, (FOG & 0xff) / 255];
    this.paint = pass(this.painted.width, this.painted.height, Shader.from({
      gl: { vertex: VEIL_VERTEX, fragment: VEIL_FRAGMENT },
      resources: {
        uField: this.field.source,
        veil: {
          uSize: size,
          uFrom: { value: shape.from, type: 'f32' },
          uTo: { value: shape.to, type: 'f32' },
          uFog: { value: fog, type: 'vec3<f32>' },
          uAlpha: { value: FOG_ALPHA, type: 'f32' },
        },
      },
    }));
    this.veil = new Sprite(this.painted);
    this.veil.scale.set(cellSize / TEXELS_PER_CELL);
    this.veil.visible = false;
    this.container.addChild(this.veil);
  }

  update({ snapshot }: Frame): void {
    if (!snapshot) return;
    if (snapshot.viewer === 'all') {
      this.veil.visible = false;
      this.shown = undefined;
      return;
    }
    this.veil.visible = true;
    if (this.shown && sameWords(this.shown, snapshot.fog)) return;
    this.shown = snapshot.fog.slice();
    hiddenTexels(snapshot.fog, this.grid, this.texels);
    this.hidden.update();
    this.renderer.render({ container: this.rows.scene, target: this.across, clear: true });
    this.renderer.render({ container: this.columns.scene, target: this.field, clear: true });
    this.renderer.render({ container: this.paint.scene, target: this.painted, clear: true });
  }

  destroy(): void {
    // The shaders first: they hold the textures.
    for (const { scene, mesh } of [this.rows, this.columns, this.paint]) {
      mesh.shader?.destroy();
      mesh.geometry.destroy();
      scene.destroy({ children: true });
    }
    this.container.destroy({ children: true });
    this.across.destroy(true);
    this.field.destroy(true);
    this.painted.destroy(true);
    this.hidden.destroy();
  }
}

/** A quad rendered alone into a texture: in a container of its own, as the scene's root. */
type Pass = { scene: Container; mesh: Mesh<MeshGeometry, Shader> };

/** A `width` × `height` quad from the origin (px of its target), drawn by `shader`. */
function pass(width: number, height: number, shader: Shader): Pass {
  const geometry = new MeshGeometry({
    positions: new Float32Array([0, 0, width, 0, width, height, 0, height]),
    uvs: new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]),
    indices: new Uint32Array([0, 1, 2, 0, 2, 3]),
  });
  const mesh = new Mesh<MeshGeometry, Shader>({ geometry, shader });
  return { scene: new Container({ children: [mesh] }), mesh };
}

function sameWords(a: Uint32Array, b: Uint32Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
