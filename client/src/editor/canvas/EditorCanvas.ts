// The editor's Pixi stage: the map as the chosen view shows it (the compiled look, or the sim
// grid), the tracing images over it, the overlay over those, and the camera (the game's
// camera maths and input: wheel to zoom, right- or middle-drag and WASD to pan, Home to
// fit). The map gets a margin, so its edges can be worked on, and the camera's room grows to
// take in tracing images that lie past it.
import { Application, Assets, Container, Graphics, Sprite, type Texture } from 'pixi.js';
import type { Drawing } from '../../bridge/mapSource';
import type { MapDef } from '../../bridge/protocol';
import { type Camera, clamp, fit, panBy, screenToWorld, type Size, zoomAt } from '../../render/camera';
import { attachCameraInput, type CameraInput } from '../../render/cameraInput';
import { paintDrawing } from '../../render/ground/paint';
import type { View } from '../doc/store';
import { box, type Template } from '../doc/templates';
import { gridView } from './gridView';
import { EditOverlay, type OverlayInput } from './overlay';

/** Room around the map, as a share of its longer side. */
const MARGIN = 0.08;
const BACKGROUND = 0x30353a;

/** What the base layers show: the view, and the compile they come from. */
export type Picture = { view: View; drawing: Drawing | undefined; map: MapDef | undefined };

/** The tracing images to show, and where their files are. */
export type TemplatePicture = { list: readonly Template[]; url: (file: string) => string; view: View };

/** `[x0, y0, x1, y1]` in meters. */
type Box = [number, number, number, number];

export class EditorCanvas {
  private readonly world = new Container();
  private readonly base = new Container();
  private readonly templates = new Container();
  private readonly overlay = new EditOverlay();
  private readonly input: CameraInput;
  private camera: Camera = { center: { x: 0, y: 0 }, zoom: 1 };
  private size: Size = { width: 1, height: 1 };
  /** The world point at the camera space's origin: the top-left of the room, margin and all. */
  private origin: [number, number] = [0, 0];
  private extra: Box | undefined;
  private picture: Picture | undefined;
  private overlayInput: Omit<OverlayInput, 'zoom'> | undefined;
  private dirty = true;
  private readonly sprites = new Map<string, { sprite: Sprite; file: string }>();
  private readonly textures = new Map<string, Promise<Texture>>();

  private constructor(
    private readonly app: Application,
    private readonly onZoom: (zoom: number) => void,
    private readonly onAspect: (file: string, aspect: number) => void,
  ) {
    this.world.addChild(this.base, this.templates, this.overlay.container);
    app.stage.addChild(this.world);
    this.input = attachCameraInput(app.canvas, window, {
      zoomAt: (screen, factor) => this.moveCamera((c) => zoomAt(c, screen, factor, this.viewport(), this.bounds())),
      panBy: (delta) => this.moveCamera((c) => panBy(c, delta, this.viewport(), this.bounds())),
      fit: () => this.fit(),
    });
    app.ticker.add(() => this.frame());
  }

  static async mount(host: HTMLElement, onZoom: (zoom: number) => void, onAspect: (file: string, aspect: number) => void): Promise<EditorCanvas> {
    const app = new Application();
    await app.init({ background: BACKGROUND, resizeTo: host, antialias: true, resolution: window.devicePixelRatio, autoDensity: true });
    host.appendChild(app.canvas);
    return new EditorCanvas(app, onZoom, onAspect);
  }

  get canvas(): HTMLCanvasElement {
    return this.app.canvas;
  }

  /** Screen px per meter. */
  get zoom(): number {
    return this.camera.zoom;
  }

  /** The largest texture side this GPU draws. */
  get maxTexture(): number {
    const gl = document.createElement('canvas').getContext('webgl2');
    return (gl?.getParameter(gl.MAX_TEXTURE_SIZE) as number | undefined) ?? 4096;
  }

  /** The world point (m) in the middle of the view. */
  get viewCentre(): [number, number] {
    return [this.camera.center.x + this.origin[0], this.camera.center.y + this.origin[1]];
  }

  /** The map's size: the camera fits it when it changes. */
  setSize(size: Size): void {
    if (size.width === this.size.width && size.height === this.size.height) return;
    this.size = size;
    this.reframe();
    this.fit();
  }

  setPicture(picture: Picture): void {
    const p = this.picture;
    if (p && p.view === picture.view && p.drawing === picture.drawing && p.map === picture.map) return;
    this.picture = picture;
    for (const child of this.base.removeChildren()) child.destroy({ children: true });
    if (picture.view === 'grid') {
      if (picture.map) this.base.addChild(gridView(picture.map));
    } else if (picture.drawing) {
      const painted = paintDrawing(picture.drawing);
      this.base.addChild(painted.ground, painted.structures, painted.labels);
    }
    // The game shows nothing past the map's edge; the edit view does, to work on it.
    const d = picture.drawing;
    const clip = picture.view === 'preview' && d ? new Graphics().rect(0, 0, d.width, d.height).fill(0xffffff) : null;
    if (clip) this.base.addChild(clip);
    this.base.mask = clip;
  }

  /** The tracing images, over the ground and under the overlay; none in the preview. */
  setTemplates(picture: TemplatePicture, aspects: Readonly<Record<string, number>>): void {
    const shown = picture.view === 'preview' ? [] : picture.list.filter((t) => t.shown);
    for (const [id, s] of this.sprites) {
      if (!shown.some((t) => t.id === id && t.file === s.file)) {
        s.sprite.destroy();
        this.sprites.delete(id);
      }
    }
    for (const t of shown) {
      let entry = this.sprites.get(t.id);
      if (!entry) {
        const sprite = new Sprite();
        sprite.visible = false;
        this.templates.addChild(sprite);
        entry = { sprite, file: t.file };
        this.sprites.set(t.id, entry);
        const url = picture.url(t.file);
        let texture = this.textures.get(url);
        if (!texture) {
          texture = Assets.load<Texture>({ src: url, loadParser: 'loadTextures' });
          this.textures.set(url, texture);
        }
        const target = entry;
        void texture
          .then((tex) => {
            if (target.sprite.destroyed) return;
            target.sprite.texture = tex;
            target.sprite.visible = true;
            this.onAspect(t.file, tex.height / tex.width);
          })
          .catch(() => this.textures.delete(url));
      }
      const s = entry.sprite;
      s.position.set(t.at[0], t.at[1]);
      s.rotation = (t.angle * Math.PI) / 180;
      s.alpha = t.opacity;
      const aspect = aspects[t.file];
      if (aspect !== undefined) {
        s.width = t.width;
        s.height = t.width * aspect;
      }
    }
    // The room grows to take in what's shown.
    const boxes = shown.flatMap((t) => (aspects[t.file] === undefined ? [] : [box(t, aspects[t.file] ?? 1)]));
    const extra: Box | undefined =
      boxes.length === 0
        ? undefined
        : [Math.min(...boxes.map((b) => b[0])), Math.min(...boxes.map((b) => b[1])), Math.max(...boxes.map((b) => b[2])), Math.max(...boxes.map((b) => b[3]))];
    if (JSON.stringify(extra) !== JSON.stringify(this.extra)) {
      this.extra = extra;
      this.reframe();
    }
    this.dirty = true;
  }

  setOverlay(input: Omit<OverlayInput, 'zoom'>): void {
    this.overlayInput = input;
    this.dirty = true;
  }

  /** The world point (m) under a point of the canvas (px). */
  worldAt(screen: { x: number; y: number }): [number, number] {
    const p = screenToWorld(this.camera, screen, this.viewport());
    return [p.x + this.origin[0], p.y + this.origin[1]];
  }

  /** Centers the view on a point (m), zooming in to at least `zoom`. */
  lookAt(at: [number, number], zoom = this.camera.zoom): void {
    const [ox, oy] = this.origin;
    this.moveCamera(() => clamp({ center: { x: at[0] - ox, y: at[1] - oy }, zoom: Math.max(zoom, this.camera.zoom) }, this.viewport(), this.bounds()));
  }

  fit(): void {
    this.moveCamera(() => fit(this.viewport(), this.bounds()));
  }

  setInput(state: 'on' | 'off'): void {
    this.input.set(state);
  }

  /** The room the camera may show: the map, the shown templates and a margin, in meters. */
  private room(): Box {
    const m = Math.max(this.size.width, this.size.height) * MARGIN;
    const [x0, y0, x1, y1] = this.extra ?? [0, 0, this.size.width, this.size.height];
    return [Math.min(0, x0) - m, Math.min(0, y0) - m, Math.max(this.size.width, x1) + m, Math.max(this.size.height, y1) + m];
  }

  /** Moves the camera space's origin to the room's corner, the view staying where it was. */
  private reframe(): void {
    const [x0, y0] = this.room();
    const [ox, oy] = this.origin;
    this.camera = { ...this.camera, center: { x: this.camera.center.x + ox - x0, y: this.camera.center.y + oy - y0 } };
    this.origin = [x0, y0];
    this.dirty = true;
  }

  private bounds(): Size {
    const [x0, y0, x1, y1] = this.room();
    return { width: x1 - x0, height: y1 - y0 };
  }

  private viewport(): Size {
    return { width: this.app.screen.width, height: this.app.screen.height };
  }

  private moveCamera(move: (camera: Camera) => Camera): void {
    const before = this.camera.zoom;
    this.camera = move(this.camera);
    this.dirty = true;
    if (this.camera.zoom !== before) this.onZoom(this.camera.zoom);
  }

  private frame(): void {
    this.input.update(this.app.ticker.deltaMS);
    const view = this.viewport();
    const { zoom, center } = this.camera;
    const [ox, oy] = this.origin;
    this.world.scale.set(zoom);
    this.world.position.set(view.width / 2 - (center.x + ox) * zoom, view.height / 2 - (center.y + oy) * zoom);
    if (this.dirty && this.overlayInput) {
      this.overlay.update({ ...this.overlayInput, zoom });
      this.dirty = false;
    }
  }
}
