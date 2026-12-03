// The document the editor works on: a map source with every list present, and the way the
// editor names one feature in it (`{ list: 'roads', id: 'r3' }`).
import type {
  Approach,
  Area,
  Bridge,
  Building,
  Hill,
  Label,
  Line,
  MapPoint,
  MapSource,
  Point,
  Road,
  Sector,
} from '../../bridge/mapSource';

export type Features = {
  areas: Area;
  hills: Hill;
  lines: Line;
  roads: Road;
  buildings: Building;
  bridges: Bridge;
  sectors: Sector;
  points: MapPoint;
  approaches: Approach;
  labels: Label;
};

export type ListName = keyof Features;
export type Feature = Features[ListName];

/** The lists in the source's order, which is also the layers list's order. */
export const LISTS: readonly ListName[] = ['areas', 'hills', 'lines', 'roads', 'buildings', 'bridges', 'sectors', 'points', 'approaches', 'labels'];

/** A source with every list present. */
export type Doc = Omit<MapSource, ListName> & { [K in ListName]: Features[K][] };

/** One feature: its list and its id. */
export type FeatureKey = { list: ListName; id: string };

/** The lists whose features are drawn along points (the rest are rectangles or one point). */
export type PathList = 'areas' | 'hills' | 'lines' | 'roads' | 'sectors' | 'approaches';
export type PathFeature = Features[PathList];

export const PATH_LISTS: readonly PathList[] = ['areas', 'hills', 'lines', 'roads', 'sectors', 'approaches'];

/** Whether the list's paths are closed rings. */
export function isRing(list: PathList): boolean {
  return list === 'areas' || list === 'hills' || list === 'sectors';
}

export function isPathList(list: ListName): list is PathList {
  return (PATH_LISTS as readonly string[]).includes(list);
}

/** The id prefix of each list's features: `a1`, `r3`, `ap2`. */
export const ID_PREFIX: Record<ListName, string> = {
  areas: 'a',
  hills: 'h',
  lines: 'l',
  roads: 'r',
  buildings: 'b',
  bridges: 'x',
  sectors: 's',
  points: 'p',
  approaches: 'ap',
  labels: 't',
};

export function toDoc(source: MapSource): Doc {
  return {
    ...source,
    areas: source.areas ?? [],
    hills: source.hills ?? [],
    lines: source.lines ?? [],
    roads: source.roads ?? [],
    buildings: source.buildings ?? [],
    bridges: source.bridges ?? [],
    sectors: source.sectors ?? [],
    points: source.points ?? [],
    approaches: source.approaches ?? [],
    labels: source.labels ?? [],
  };
}

export function sameKey(a: FeatureKey, b: FeatureKey): boolean {
  return a.list === b.list && a.id === b.id;
}

export type { Point };
