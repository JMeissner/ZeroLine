// The editor's Pixi stage: the map as the chosen view shows it (the compiled look, or the sim
// grid), the overlay over it, and the camera (the game's camera maths and input: wheel to
// zoom, right- or middle-drag and WASD to pan, Home to fit). The map gets a margin, so its
// edges can be worked on.
import { Application, Container, Graphics } from 'pixi.js';
import type { Drawing } from '../../bridge/mapSource';
import type { MapDef } from '../../bridge/protocol';
import { type Camera, clamp, fit, panBy, screenToWorld, type Size, zoomAt } from '../../render/camera';
import { attachCameraInput, type CameraInput } from '../../render/cameraInput';
import type { View } from '../doc/store';
import { gridView } from './gridView';
import { EditOverlay, type OverlayInput } from './overlay';
import { paintDrawing } from '../../render/ground/paint';

/** Room around the map, as a share of its longer side. */
const MARGIN = 0.08;
const BACKGROUND = 0x30353a;

/** What the base layers show: the view, and the compile they come from. */
export type Picture = { view: View; drawing: Drawing | undefined; map: MapDef | undefined };

export class EditorCanvas {
  private readonly world = new Container();
  private readonly base = new Container();
  private readonly overlay = new EditOverlay();
  private readonly input: CameraInput;
  private camera: Camera = { center: { x: 0, y: 0 }, zoom: 1 };
  private size: Size = { width: 1, height: 1 };
  private picture: Picture | undefined;
  private overlayInput: Omit<OverlayInput, 'zoom'> | undefined;
  private dirty = true;

  private constructor(
    private readonly app: Application,
    private readonly onZoom: (zoom: number) => void,
  ) {
    this.world.addChild(this.base, this.overlay.container);
    app.stage.addChild(this.world);
    this.input = attachCameraInput(app.canvas, window, {
      zoomAt: (screen, factor) => this.moveCamera((c) => zoomAt(c, screen, factor, this.viewport(), this.bounds())),
      panBy: (delta) => this.moveCamera((c) => panBy(c, delta, this.viewport(), this.bounds())),
      fit: () => this.fit(),
    });
    app.ticker.add(() => this.frame());
  }

  static async mount(host: HTMLElement, onZoom: (zoom: number) => void): Promise<EditorCanvas> {
    const app = new Application();
    await app.init({ background: BACKGROUND, resizeTo: host, antialias: true, resolution: window.devicePixelRatio, autoDensity: true });
    host.appendChild(app.canvas);
    return new EditorCanvas(app, onZoom);
  }

  get canvas(): HTMLCanvasElement {
    return this.app.canvas;
  }

  /** Screen px per meter. */
  get zoom(): number {
    return this.camera.zoom;
  }

  /** The map's size: the camera fits it when it changes. */
  setSize(size: Size): void {
    if (size.width === this.size.width && size.height === this.size.height) return;
    this.size = size;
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

  setOverlay(input: Omit<OverlayInput, 'zoom'>): void {
    this.overlayInput = input;
    this.dirty = true;
  }

  /** The world point (m) under a point of the canvas (px). */
  worldAt(screen: { x: number; y: number }): [number, number] {
    const p = screenToWorld(this.camera, screen, this.viewport());
    const m = this.margin();
    return [p.x - m, p.y - m];
  }

  /** Centers the view on a point (m), zooming in to at least `zoom`. */
  lookAt(at: [number, number], zoom = this.camera.zoom): void {
    const m = this.margin();
    this.moveCamera(() => clamp({ center: { x: at[0] + m, y: at[1] + m }, zoom: Math.max(zoom, this.camera.zoom) }, this.viewport(), this.bounds()));
  }

  fit(): void {
    this.moveCamera(() => fit(this.viewport(), this.bounds()));
  }

  setInput(state: 'on' | 'off'): void {
    this.input.set(state);
  }

  private margin(): number {
    return Math.max(this.size.width, this.size.height) * MARGIN;
  }

  private bounds(): Size {
    const m = 2 * this.margin();
    return { width: this.size.width + m, height: this.size.height + m };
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
    const m = this.margin();
    const { zoom, center } = this.camera;
    this.world.scale.set(zoom);
    this.world.position.set(view.width / 2 - (center.x - m) * zoom, view.height / 2 - (center.y - m) * zoom);
    if (this.dirty && this.overlayInput) {
      this.overlay.update({ ...this.overlayInput, zoom });
      this.dirty = false;
    }
  }
}
