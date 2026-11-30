import { Application, Container, type Ticker } from 'pixi.js';
import { decodeSectors, decodeTerrain } from '../bridge/mapGrid';
import type { Catalog, MapDef, MissionResult, TickEvents } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { AgentLayer } from './AgentLayer';
import {
  type Camera,
  clamp,
  fit,
  panBy,
  type Point,
  relativeZoom,
  screenToWorld,
  type Size,
  zoomAt,
} from './camera';
import { attachCameraInput, type CameraInput } from './cameraInput';
import { EffectLayer } from './EffectLayer';
import { FogLayer } from './FogLayer';
import { IntelLayer } from './IntelLayer';
import { ObjectiveLayer } from './ObjectiveLayer';
import { DebriefLayer } from './DebriefLayer';
import { DeploymentLayer } from './DeploymentLayer';
import { type Layer, type Marks, NO_MARKS } from './Layer';
import { alphaAt } from './interpolate';
import { OverlayLayer } from './OverlayLayer';
import { StrikeLayer } from './StrikeLayer';
import { StructureLayer } from './StructureLayer';
import { TerrainLayer } from './TerrainLayer';
import { TerritoryLayer } from './TerritoryLayer';
import { ZoneLayer } from './ZoneLayer';

const BACKGROUND = 0x1b2016;

export type RendererOptions = {
  /** Called when the zoom relative to the fitted view changes (1 = whole map). */
  onZoom?: (relativeZoom: number) => void;
};

type Latest = { snapshot: Snapshot; tickMs: number; receivedAtMs: number };

/** The map and the view of it, once `showMap` was called. */
type Shown = {
  map: MapDef;
  bounds: Size;
  camera: Camera;
  /** Built once per map: it outlives a restart. */
  terrain: TerrainLayer;
  layers: Layer[];
  debrief: DebriefLayer;
  effects: EffectLayer;
  territory: TerritoryLayer;
  intel: IntelLayer;
  strikes: StrikeLayer;
};

/**
 * The battlefield canvas. Owns the Pixi app and the camera; draws its layers in order
 * (terrain, structures, territory, deployment area, zones, fog, the enemy's plan, agents,
 * strikes, effects, overlay, the debrief's marks) under the camera. Nothing is drawn before
 * `showMap`, so a map the sim rejected is never drawn; showing the same map again (a
 * restart) keeps the terrain and the camera and starts every other layer fresh. The canvas
 * carries `data-strikes` (strikes drawn), `data-blasts` (explosions shown so far),
 * `data-outcome` (`won`, `lost` or empty) and `data-wired` (bridges the viewer has wired),
 * for the e2e tests.
 */
export class Renderer {
  private readonly world = new Container();
  private readonly agents: AgentLayer;
  private readonly input: CameraInput;
  private shown: Shown | undefined;
  private latest: Latest | undefined;
  private viewport: Size;
  /** The relative zoom last passed to `onZoom`. */
  private reportedZoom: number | undefined;
  private marks: Marks = NO_MARKS;
  private blasts = 0;

  private constructor(
    private readonly app: Application,
    private readonly options: RendererOptions,
  ) {
    this.agents = AgentLayer.create(app.renderer);
    this.world.visible = false;
    app.stage.addChild(this.world);
    this.viewport = { width: app.screen.width, height: app.screen.height };
    this.input = attachCameraInput(app.canvas, window, {
      zoomAt: (screen, factor) => this.moveCamera((c, b) => zoomAt(c, screen, factor, this.viewport, b)),
      panBy: (delta) => this.moveCamera((c, b) => panBy(c, delta, this.viewport, b)),
      fit: () => this.moveCamera((_, b) => fit(this.viewport, b)),
    });
    app.ticker.add((ticker) => this.frame(ticker));
  }

  static async mount(host: HTMLElement, options: RendererOptions = {}): Promise<Renderer> {
    const app = new Application();
    await app.init({ background: BACKGROUND, resizeTo: host, antialias: true });
    host.appendChild(app.canvas);
    return new Renderer(app, options);
  }

  /** Draws `map` (which the sim has accepted) and fits the view to it. The catalog sizes
   * the agents. */
  showMap(map: MapDef, catalog: Catalog): void {
    this.agents.setCatalog(catalog);
    const same = this.shown?.map === map ? this.shown : undefined;
    for (const layer of this.shown?.layers ?? []) {
      if (layer !== this.agents && layer !== same?.terrain) layer.destroy();
    }
    this.latest = undefined;
    const effects = new EffectLayer(catalog);
    const sectors = decodeSectors(map);
    const terrain = same?.terrain ?? new TerrainLayer(map, decodeTerrain(map));
    const territory = new TerritoryLayer(map, sectors);
    const intel = new IntelLayer(map, sectors);
    const strikes = new StrikeLayer(catalog);
    const debrief = new DebriefLayer(map);
    const layers = [
      terrain,
      new StructureLayer(map, catalog),
      territory,
      new ObjectiveLayer(map, sectors, catalog),
      new DeploymentLayer(map, sectors, catalog),
      new ZoneLayer(map),
      new FogLayer(catalog.sightGrid),
      intel,
      this.agents,
      strikes,
      effects,
      new OverlayLayer(catalog, map),
      debrief,
    ];
    this.world.removeChildren();
    this.world.addChild(...layers.map((l) => l.container));
    const bounds = { width: map.width * map.cellSize, height: map.height * map.cellSize };
    const camera = same?.camera ?? fit(this.viewport, bounds);
    this.shown = { map, bounds, camera, terrain, layers, debrief, effects, territory, intel, strikes };
    this.world.visible = true;
    this.applyCamera();
  }

  /** The decided battle's result, drawn over the frozen field; none clears it. */
  setResult(result: MissionResult | undefined): void {
    this.shown?.debrief.setResult(result);
  }

  /** The newest snapshot; it's drawn interpolated over the next `tickMs`. */
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.latest = { snapshot, tickMs, receivedAtMs: performance.now() };
  }

  /** The events of the steps behind the snapshot at `tick`: tracers, blasts, deaths,
   * sectors changing hands, and the enemy commander's reports. */
  addEvents(events: readonly TickEvents[], tick: number, tickMs: number): void {
    if (events.length === 0) return;
    this.shown?.effects.add(events, tick, tickMs);
    this.shown?.territory.addEvents(events);
    this.shown?.intel.addEvents(events);
    for (const { events: list } of events) this.blasts += list.filter((e) => e.kind === 'explosion').length;
    this.app.canvas.dataset.blasts = String(this.blasts);
  }

  /** What the active tool has selected (highlighted; a squad with its order drawn) and
   * the shape it's drawing. */
  setMarks(marks: Marks): void {
    this.marks = marks;
  }

  /** The world point (meters) under a canvas point (px), once a map is shown. For the tools. */
  screenToWorld(p: Point): Point | undefined {
    return this.shown && screenToWorld(this.shown.camera, p, this.viewport);
  }

  fps(): number {
    return this.app.ticker.FPS;
  }

  destroy(): void {
    this.input.detach();
    for (const layer of this.shown?.layers ?? [this.agents]) layer.destroy();
    this.app.destroy(true);
  }

  private moveCamera(move: (camera: Camera, bounds: Size) => Camera): void {
    if (!this.shown) return;
    this.shown.camera = move(this.shown.camera, this.shown.bounds);
    this.applyCamera();
  }

  private frame(ticker: Ticker): void {
    this.input.update(ticker.deltaMS);
    this.keepViewport();
    const shown = this.shown;
    if (!shown) return;
    const latest = this.latest;
    const frame = {
      snapshot: latest?.snapshot,
      alpha: latest ? alphaAt(performance.now(), latest.receivedAtMs, latest.tickMs) : 1,
      camera: shown.camera,
      marks: this.marks,
    };
    for (const layer of shown.layers) layer.update(frame);
    const data = this.app.canvas.dataset;
    const strikes = String(shown.strikes.drawn);
    if (data.strikes !== strikes) data.strikes = strikes;
    const outcome = latest?.snapshot.outcome?.kind ?? '';
    if (data.outcome !== outcome) data.outcome = outcome;
    const wired = String(latest?.snapshot.destructibles.filter((d) => d.wiring >= 1).length ?? 0);
    if (data.wired !== wired) data.wired = wired;
  }

  /** On resize, keeps the center and re-clamps. */
  private keepViewport(): void {
    const { width, height } = this.app.screen;
    if (width === this.viewport.width && height === this.viewport.height) return;
    this.viewport = { width, height };
    this.moveCamera((c, b) => clamp(c, this.viewport, b));
  }

  private applyCamera(): void {
    if (!this.shown) return;
    const { camera, bounds } = this.shown;
    this.world.scale.set(camera.zoom);
    this.world.position.set(
      this.viewport.width / 2 - camera.center.x * camera.zoom,
      this.viewport.height / 2 - camera.center.y * camera.zoom,
    );
    const zoom = relativeZoom(camera, this.viewport, bounds);
    if (this.reportedZoom === undefined || Math.abs(zoom - this.reportedZoom) > 1e-3) {
      this.reportedZoom = zoom;
      this.options.onZoom?.(zoom);
    }
  }
}
