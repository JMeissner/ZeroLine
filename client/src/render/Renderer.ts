import { Application, Container, Graphics, type Ticker, UPDATE_PRIORITY } from 'pixi.js';
import { decodeSectors } from '../bridge/mapGrid';
import type { Catalog, MapDef, MissionResult, TickEvents } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { AgentLayer } from './AgentLayer';
import { AgentPicture } from './agentPicture';
import { AssetLayer } from './AssetLayer';
import type { Approach } from './approach';
import { ApproachLayer } from './ApproachLayer';
import {
  type Camera,
  clamp,
  fit,
  lookAt,
  movedMoreThan,
  panBy,
  type Point,
  type Rect,
  relativeZoom,
  screenToWorld,
  type Size,
  viewRect,
  zoomAt,
} from './camera';
import { attachCameraInput, type CameraInput } from './cameraInput';
import { EffectLayer } from './EffectLayer';
import { FlightLayer } from './FlightLayer';
import { FogLayer } from './FogLayer';
import { FrameMeter, type FrameStats } from './frameMeter';
import type { MapLook } from './ground/look';
import { IntelLayer } from './IntelLayer';
import { MarkerLayer } from './MarkerLayer';
import { MountLayer } from './MountLayer';
import { ObjectiveLayer } from './ObjectiveLayer';
import { DebriefLayer } from './DebriefLayer';
import { DeploymentLayer } from './DeploymentLayer';
import { type Layer, type Marks, NO_MARKS } from './Layer';
import { alphaAt } from './interpolate';
import { OverlayLayer } from './OverlayLayer';
import { ReachLayer } from './ReachLayer';
import { RecruitLayer } from './RecruitLayer';
import { StrikeLayer } from './StrikeLayer';
import { StructureLayer } from './StructureLayer';
import { SymbolLayer } from './SymbolLayer';
import { TerrainLayer } from './TerrainLayer';
import { TerritoryLayer } from './TerritoryLayer';
import { VehicleLayer } from './VehicleLayer';
import { WreckLayer } from './WreckLayer';
import { ZoneLayer } from './ZoneLayer';

/** Around the map, when it's narrower than the canvas. */
const BACKGROUND = 0x1b2016;
/** The camera's view is reported when an edge moved more than this, m. */
const CAMERA_REPORT_M = 1;
/** Layers that change rarely: each keeps its own render group, so it's batched again only
 * when it changes, not whenever an effect or a marker comes or goes. */
const STILL_LAYERS = new Set(['structures', 'territory', 'objective', 'deployment', 'zones', 'approaches']);

/** High: the device's pixel ratio, antialiased. Low: one pixel per CSS pixel, without. */
export type Quality = 'high' | 'low';

export type RendererOptions = {
  /** Called when the zoom relative to the fitted view changes (1 = whole map). */
  onZoom?: (relativeZoom: number) => void;
  /** Called with the camera's view in meters, at most once a frame, when it moved. */
  onCamera?: (view: Rect) => void;
  quality?: Quality;
};

function resolutionOf(quality: Quality): number {
  return quality === 'high' ? Math.max(1, window.devicePixelRatio || 1) : 1;
}

type Latest = { snapshot: Snapshot; tickMs: number; receivedAtMs: number };

/** The map and the view of it, once `showMap` was called. */
type Shown = {
  map: MapDef;
  bounds: Size;
  camera: Camera;
  /** Built once per map: it outlives a restart. */
  terrain: TerrainLayer;
  layers: Layer[];
  /** Each layer's name, for the frame meter, in the same order. */
  names: string[];
  debrief: DebriefLayer;
  effects: EffectLayer;
  territory: TerritoryLayer;
  intel: IntelLayer;
  wrecks: WreckLayer;
  strikes: StrikeLayer;
  recruits: RecruitLayer;
  flights: FlightLayer;
  zones: ZoneLayer;
  symbols: SymbolLayer;
  approaches: ApproachLayer;
};

/**
 * The battlefield canvas. Owns the Pixi app and the camera; draws its layers in order
 * (terrain, structures, territory, deployment area, zones, fog, the enemy's plan, wrecks,
 * the player's sight and fire ranges, mortars set up, agents: dots, their markers, vehicles; map symbols zoomed out; strikes and shells,
 * effects, planes and drones, overlay, the debrief's marks)
 * under the camera, clipped to the map's bounds (its smoothed curves run a little past
 * them; planes and drones slide in over the edge). Nothing is drawn before
 * `showMap`, so a map the sim rejected is never drawn; showing the same map again (a
 * restart) keeps the terrain and the camera and starts every other layer fresh. The view
 * fills the canvas, or a frame in it (`fitInto`, the debrief). The canvas carries
 * `data-strikes` (strikes drawn), `data-blasts` (explosions shown so far), `data-outcome`
 * (`won`, `lost` or empty), `data-wired` (bridges the viewer has wired), `data-zones`
 * (zones drawn), `data-symbols` (map symbols drawn), `data-flights` (shells, planes and
 * drones in the air) and `data-camera` (the view's center,
 * m), for the e2e tests.
 */
export class Renderer {
  private readonly world = new Container();
  /** The map's bounds, in the world: its mask. */
  private readonly clip = new Graphics();
  /** What the agent layers share each frame; they outlive a restart. */
  private readonly picture = new AgentPicture();
  private readonly agents: AgentLayer;
  private readonly markers: MarkerLayer;
  private readonly vehicles: VehicleLayer;
  private readonly input: CameraInput;
  private shown: Shown | undefined;
  private latest: Latest | undefined;
  private viewport: Size;
  /** The relative zoom last passed to `onZoom`. */
  private reportedZoom: number | undefined;
  private marks: Marks = NO_MARKS;
  private blasts = 0;
  private approaches: readonly Approach[] = [];
  private look: MapLook | undefined;
  /** The part of the canvas the map is fitted into (the debrief's frame), and the camera
   * from before. */
  private frameRect: { rect: Rect; before: Camera | undefined } | undefined;
  private reportedView: Rect | undefined;
  private readonly meter = new FrameMeter();
  /** This frame's layer updates, ms. */
  private drawMs = 0;
  /** When Pixi's render began this frame (`performance.now()`). */
  private renderStartMs = 0;

  private constructor(
    private readonly app: Application,
    private readonly options: RendererOptions,
  ) {
    this.agents = AgentLayer.create(app.renderer, this.picture);
    this.markers = MarkerLayer.create(app.renderer, this.picture);
    this.vehicles = new VehicleLayer(app.renderer, this.picture);
    this.world.visible = false;
    this.world.mask = this.clip;
    app.stage.addChild(this.world);
    this.viewport = { width: app.screen.width, height: app.screen.height };
    this.input = attachCameraInput(app.canvas, window, {
      zoomAt: (screen, factor) => this.moveCamera((c, b) => zoomAt(c, screen, factor, this.viewport, b)),
      panBy: (delta) => this.moveCamera((c, b) => panBy(c, delta, this.viewport, b)),
      fit: () => this.moveCamera((_, b) => fit(this.view(), b)),
    });
    app.ticker.add((ticker) => this.frame(ticker));
    // Pixi renders at LOW priority: these two bracket it.
    app.ticker.add(() => (this.renderStartMs = performance.now()), undefined, UPDATE_PRIORITY.LOW + 1);
    app.ticker.add((ticker) => this.measure(ticker), undefined, UPDATE_PRIORITY.UTILITY);
  }

  static async mount(host: HTMLElement, options: RendererOptions = {}): Promise<Renderer> {
    const app = new Application();
    const quality = options.quality ?? 'high';
    await app.init({
      background: BACKGROUND,
      resizeTo: host,
      antialias: quality === 'high',
      resolution: resolutionOf(quality),
      autoDensity: true,
    });
    host.appendChild(app.canvas);
    return new Renderer(app, options);
  }

  /** Sharper or softer: the resolution changes now; antialiasing is set when the canvas is
   * made, so it follows on the next start. */
  setQuality(quality: Quality): void {
    const resolution = resolutionOf(quality);
    if (this.app.renderer.resolution === resolution) return;
    this.app.renderer.resize(this.app.screen.width, this.app.screen.height, resolution);
  }

  /** Whether the camera listens to the mouse and keys (off on menus). */
  setInput(state: 'on' | 'off'): void {
    this.input.set(state);
  }

  /** The enemy's approaches, drawn in the briefing and prep (from the next `showMap` on,
   * and now if a map is shown). */
  setApproaches(approaches: readonly Approach[]): void {
    this.approaches = approaches;
    this.shown?.approaches.set(approaches);
  }

  /** How the map looks, from the next `showMap` on. */
  setLook(look: MapLook): void {
    this.look = look;
  }

  /** Centers the view on `point` (m): a click on the minimap. */
  lookAt(point: Point): void {
    this.moveCamera((c, b) => lookAt(c, point, this.viewport, b));
  }

  /** Fits the map into `rect` (canvas px) and draws it there (the debrief's frame); none
   * gives the whole canvas back, with the camera from before. */
  fitInto(rect: Rect | undefined): void {
    if (rect) {
      const before = this.frameRect ? this.frameRect.before : this.shown?.camera;
      this.frameRect = { rect, before };
      this.viewport = { width: rect.width, height: rect.height };
      this.moveCamera((_, b) => fit(this.viewport, b));
      return;
    }
    const before = this.frameRect?.before;
    if (!this.frameRect) return;
    this.frameRect = undefined;
    this.viewport = { width: this.app.screen.width, height: this.app.screen.height };
    this.moveCamera((c, b) => clamp(before ?? c, this.viewport, b));
  }

  /** Draws `map` (which the sim has accepted) in its look (`setLook`, which must come
   * first) and fits the view to it. The catalog sizes the agents. */
  showMap(map: MapDef, catalog: Catalog): void {
    const look = this.look;
    if (!look) throw new Error('Renderer.showMap: setLook first');
    this.picture.setCatalog(catalog);
    const same = this.shown?.map === map ? this.shown : undefined;
    const kept: Layer[] = [this.agents, this.markers, this.vehicles];
    for (const layer of this.shown?.layers ?? []) {
      if (!kept.includes(layer) && layer !== same?.terrain) layer.destroy();
    }
    this.latest = undefined;
    const effects = new EffectLayer(catalog);
    const sectors = decodeSectors(map);
    const terrain = same?.terrain ?? new TerrainLayer(this.app.renderer, map, look);
    const territory = new TerritoryLayer(map, sectors);
    const intel = new IntelLayer(map, sectors);
    const wrecks = new WreckLayer(this.app.renderer, catalog);
    const strikes = new StrikeLayer(catalog);
    const recruits = new RecruitLayer();
    const debrief = new DebriefLayer(map);
    const approaches = new ApproachLayer(this.approaches, map.width * map.cellSize);
    const zones = new ZoneLayer(map);
    const symbols = new SymbolLayer(this.app.renderer, catalog, map.cellSize);
    const bounds = { width: map.width * map.cellSize, height: map.height * map.cellSize };
    const flights = new FlightLayer(this.app.renderer, catalog, bounds);
    const named: [string, Layer][] = [
      ['terrain', terrain],
      ['structures', new StructureLayer(map, catalog)],
      ['territory', territory],
      ['objective', new ObjectiveLayer(map, sectors, catalog)],
      ['deployment', new DeploymentLayer(map, sectors, catalog)],
      ['zones', zones],
      ['fog', new FogLayer(this.app.renderer, catalog.sightGrid)],
      // Over the fog: the approaches are what the player is told, not what they see.
      ['approaches', approaches],
      ['intel', intel],
      ['wrecks', wrecks],
      // Over the fog (it's what the player plans by), under the units it rings.
      ['reach', new ReachLayer(catalog, map.cellSize)],
      // Over the fog, as the units are: the sim sends only the ones the viewer knows of.
      ['assets', new AssetLayer(this.app.renderer, map, catalog)],
      ['mounts', new MountLayer(this.picture)],
      // Under the units: the way a bought squad still has to go.
      ['recruits', recruits],
      ['agents', this.agents],
      ['markers', this.markers],
      ['vehicles', this.vehicles],
      ['symbols', symbols],
      ['strikes', strikes],
      ['shells', flights.shells],
      ['effects', effects],
      // Over the fog and the blasts: they fly.
      ['flights', flights],
      ['overlay', new OverlayLayer(map)],
      ['debrief', debrief],
    ];
    for (const [name, layer] of named) if (STILL_LAYERS.has(name)) layer.container.enableRenderGroup();
    const layers = named.map(([, layer]) => layer);
    const names = named.map(([name]) => name);
    this.world.removeChildren();
    this.world.addChild(...layers.map((l) => l.container));
    this.clip.clear().rect(0, 0, bounds.width, bounds.height).fill(0xffffff);
    this.world.addChild(this.clip);
    const camera = same?.camera ?? fit(this.viewport, bounds);
    this.shown = { map, bounds, camera, terrain, layers, names, debrief, effects, territory, intel, wrecks, strikes, recruits, flights, zones, symbols, approaches };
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
    this.shown?.wrecks.addEvents(events);
    this.shown?.recruits.addEvents(events);
    this.shown?.flights.addEvents(events, tick, tickMs);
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
    const view = this.view();
    return this.shown && screenToWorld(this.shown.camera, { x: p.x - view.x, y: p.y - view.y }, this.viewport);
  }

  /** The camera's zoom (px per m), once a map is shown. For the tools (map symbols). */
  zoom(): number | undefined {
    return this.shown?.camera.zoom;
  }

  /** What the frames cost since the last call. */
  frameStats(): FrameStats {
    return this.meter.take();
  }

  destroy(): void {
    this.input.detach();
    for (const layer of this.shown?.layers ?? [this.agents, this.markers, this.vehicles]) layer.destroy();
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
    const nowMs = performance.now();
    const frame = {
      snapshot: latest?.snapshot,
      alpha: latest ? alphaAt(nowMs, latest.receivedAtMs, latest.tickMs) : 1,
      camera: shown.camera,
      view: viewRect(shown.camera, this.viewport),
      marks: this.marks,
      time: { nowMs, snapshotMs: latest?.receivedAtMs ?? nowMs, tickMs: latest?.tickMs ?? 50 },
    };
    const drawStart = performance.now();
    shown.layers.forEach((layer, i) => {
      const start = performance.now();
      layer.update(frame);
      this.meter.layer(shown.names[i] ?? '?', performance.now() - start);
    });
    this.drawMs = performance.now() - drawStart;
    this.reportCounts(shown, latest?.snapshot);
    this.reportCamera(shown.camera);
  }

  /** After Pixi rendered: the frame's times to the meter. */
  private measure(ticker: Ticker): void {
    this.meter.frame(ticker.elapsedMS, this.drawMs, performance.now() - this.renderStartMs);
    this.drawMs = 0;
  }

  /** What the e2e tests read off the canvas: counts of what's drawn, the outcome. */
  private reportCounts(shown: Shown, snapshot: Snapshot | undefined): void {
    const data = this.app.canvas.dataset;
    const set = (key: string, value: string) => {
      if (data[key] !== value) data[key] = value;
    };
    set('strikes', String(shown.strikes.drawn));
    set('zones', String(shown.zones.drawn));
    set('symbols', String(shown.symbols.drawn));
    set('flights', String(shown.flights.drawn));
    set('outcome', snapshot?.outcome?.kind ?? '');
    set('wired', String(snapshot?.destructibles.filter((d) => d.wiring >= 1).length ?? 0));
  }

  /** The camera's view to `onCamera`, when it moved more than a meter. */
  private reportCamera(camera: Camera): void {
    const view = viewRect(camera, this.viewport);
    if (!movedMoreThan(this.reportedView, view, CAMERA_REPORT_M)) return;
    this.reportedView = view;
    this.app.canvas.dataset.camera = `${Math.round(camera.center.x)},${Math.round(camera.center.y)}`;
    this.options.onCamera?.(view);
  }

  /** Where on the canvas the map is drawn: a frame, or all of it. */
  private view(): Rect {
    return this.frameRect?.rect ?? { x: 0, y: 0, width: this.viewport.width, height: this.viewport.height };
  }

  /** On resize, keeps the center and re-clamps (a frame is resized by its owner). */
  private keepViewport(): void {
    if (this.frameRect) return;
    const { width, height } = this.app.screen;
    if (width === this.viewport.width && height === this.viewport.height) return;
    this.viewport = { width, height };
    this.moveCamera((c, b) => clamp(c, this.viewport, b));
  }

  private applyCamera(): void {
    if (!this.shown) return;
    const { camera, bounds } = this.shown;
    const view = this.view();
    this.world.scale.set(camera.zoom);
    this.world.position.set(
      view.x + view.width / 2 - camera.center.x * camera.zoom,
      view.y + view.height / 2 - camera.center.y * camera.zoom,
    );
    const zoom = relativeZoom(camera, this.viewport, bounds);
    if (this.reportedZoom === undefined || Math.abs(zoom - this.reportedZoom) > 1e-3) {
      this.reportedZoom = zoom;
      this.options.onZoom?.(zoom);
    }
  }
}
