// The map editor's side of map.wasm (crates/map-wasm): the source format's types, generated
// from crates/map-source, and the calls the main thread makes (curves, file text).
// Compiling a whole map takes a while, so it runs in a worker: MapCompileClient.
import init, { flattenPath, formatSource, GroundViews, MapCompiler, resizeSource, starterMission } from '../generated/map-wasm/map_wasm';
import type { ContentDef, Edges, MapDef, MapSource, MissionProblem, MissionSetup, Point, Rect, Resized, StarterTemplate } from '../generated/map-wasm/map_wasm';

export type { GroundViews };

export type {
  Approach,
  Area,
  Bridge,
  Building,
  CompiledMap,
  DerivedBridge,
  Drawing,
  Edges,
  FeatureRef,
  Figure,
  Halo,
  Hill,
  Label,
  Line,
  MissionProblem,
  MapPoint,
  MapSource,
  Point,
  PointKind,
  Problem,
  Rect,
  Road,
  RoadBridge,
  Route,
  Sector,
  Severity,
  Size,
} from '../generated/map-wasm/map_wasm';

/** A path as the compiler draws it: through `points`, sharp at `corners`, when `smooth`. */
export type Flatten = (points: readonly Point[], smooth: boolean, closed: boolean, corners: readonly number[]) => Point[];

export type MapWasm = {
  flatten: Flatten;
  /** A source's file text, laid out as `harness map` writes it. */
  format: (source: MapSource) => string;
  /** The bridge the compiler would build where a road crosses water nearest `at`, or why
   * there's none. Paints the ground, so it takes a moment on a big map. */
  proposeBridge: (source: MapSource, at: Point) => Rect | string;
  /** Every problem with a mission on a built map, as `harness mission check` lists them. */
  checkMission: (content: ContentDef, map: MapDef, mission: MissionSetup) => MissionProblem[];
  /** The starter mission for a built map (`content/missions/starter.json`). */
  starterMission: (map: MapDef, template: StarterTemplate) => MissionSetup;
  /** The source grown or cropped at its edges (m), as `harness map resize` does it. */
  resizeSource: (source: MapSource, edges: Edges) => Resized;
  /** The gameplay views of a built map: sight, routes, where a movement class can't go. */
  groundViews: (content: ContentDef, map: MapDef) => GroundViews;
};

let loading: Promise<unknown> | undefined;

/** Loads map.wasm on this thread (once), with the map style (content/map-style.json) and
 * the movement classes (content/movement.json). */
export async function loadMapWasm(style: string, movement: string): Promise<MapWasm> {
  loading ??= init();
  await loading;
  const compiler = new MapCompiler(style, movement);
  return {
    flatten: (points, smooth, closed, corners) => flattenPath([...points], smooth, closed, [...corners]),
    format: (source) => formatSource(source),
    proposeBridge: (source, at) => {
      const p = compiler.proposeBridge(source, at[0], at[1]);
      return p.kind === 'bridge' ? p.rect : p.why;
    },
    checkMission: (content, map, mission) => compiler.checkMission(content, map, mission),
    starterMission: (map, template) => starterMission(map, template),
    resizeSource: (source, edges) => resizeSource(source, edges),
    groundViews: (content, map) => new GroundViews(content, map),
  };
}
