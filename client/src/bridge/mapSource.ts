// The map editor's side of map.wasm (crates/map-wasm): the source format's types, generated
// from crates/map-source, and the calls the main thread makes (curves, file text).
// Compiling a whole map takes a while, so it runs in a worker: MapCompileClient.
import init, { flattenPath, formatSource } from '../generated/map-wasm/map_wasm';
import type { MapSource, Point } from '../generated/map-wasm/map_wasm';

export type {
  Approach,
  Area,
  Bridge,
  Building,
  CompiledMap,
  Drawing,
  FeatureRef,
  Figure,
  Halo,
  Hill,
  Label,
  Line,
  MapPoint,
  MapSource,
  Point,
  PointKind,
  Problem,
  Rect,
  Road,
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
};

let loading: Promise<unknown> | undefined;

/** Loads map.wasm on this thread (once). */
export async function loadMapWasm(): Promise<MapWasm> {
  loading ??= init();
  await loading;
  return {
    flatten: (points, smooth, closed, corners) => flattenPath([...points], smooth, closed, [...corners]),
    format: (source) => formatSource(source),
  };
}
