// The gameplay views of the latest build (map-wasm's GroundViews): what an eye sees (the
// Sight tool), the walks from each entry (Routes) and where vehicles can't go (Vehicles).
// Built once per compile, when first asked for.
import type { GroundViews, MapWasm, Route } from '../bridge/mapSource';
import type { MapDef } from '../bridge/protocol';
import { CONTENT } from './content';

/** The movement class the Vehicles view shows (content/movement.json). */
const VEHICLE = 'vehicle';

export type ViewsPicture = { routes?: readonly Route[]; blocked?: { runs: ArrayLike<number>; cell: number } };

export function groundViews(wasm: MapWasm) {
  let built: { map: MapDef; views: GroundViews | undefined } | undefined;
  let cache: { routes?: Route[]; blocked?: Uint32Array } = {};
  const of = (map: MapDef | undefined): GroundViews | undefined => {
    if (!map) return undefined;
    if (built?.map !== map) {
      built?.views?.free();
      cache = {};
      try {
        built = { map, views: wasm.groundViews(CONTENT, map) };
      } catch {
        built = { map, views: undefined };
      }
    }
    return built.views;
  };
  return {
    sightFrom(map: MapDef | undefined) {
      const views = of(map);
      if (!views) return undefined;
      return (at: [number, number], range: number) => {
        const out = views.sightFrom(at[0], at[1], range);
        return { cell: out[0] ?? 4, cells: out.subarray(1) };
      };
    },
    picture(map: MapDef | undefined, routes: boolean, vehicles: boolean): ViewsPicture {
      const views = of(map);
      if (!views || !map) return {};
      if (routes) cache.routes ??= views.routes();
      if (vehicles) cache.blocked ??= views.blocked(VEHICLE);
      return {
        ...(routes && cache.routes ? { routes: cache.routes } : {}),
        ...(vehicles && cache.blocked ? { blocked: { runs: cache.blocked, cell: map.cellSize } } : {}),
      };
    },
  };
}
