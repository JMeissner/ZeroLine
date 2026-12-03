// What the editor needs of `content/map-style.json` (the kinds to offer, road widths, the
// smallest building) and of `content/weapons.json` (ranges, for the measure tool).

export type StyleInfo = {
  areaKinds: readonly string[];
  lineKinds: readonly string[];
  roadClasses: Readonly<Record<string, { lanes: number; width?: number | undefined }>>;
  laneWidth: number;
  shoulder: number;
  labelKinds: readonly string[];
  /** A building's shorter side and a bridge's width, at least (m). */
  minSide: number;
};

/** A weapon's range, for the measure tool's rings. */
export type Range = { name: string; range: number };

type StyleJson = {
  areas: Record<string, unknown>;
  lines: Record<string, unknown>;
  roads: { laneWidth: number; shoulder: number; classes: Record<string, { lanes: number; width?: number }>; drawOrder: string[] };
  labels: Record<string, unknown>;
  destructibles: { minSide: number };
};

export function styleInfo(json: StyleJson): StyleInfo {
  return {
    areaKinds: Object.keys(json.areas),
    lineKinds: Object.keys(json.lines),
    roadClasses: json.roads.classes,
    laneWidth: json.roads.laneWidth,
    shoulder: json.roads.shoulder,
    labelKinds: Object.keys(json.labels).filter((k) => k === 'place' || k === 'water'),
    minSide: json.destructibles.minSide,
  };
}

/** Each distinct range once, shortest first, named after the weapons that have it. */
export function weaponRanges(weapons: readonly { name: string; range: number }[]): Range[] {
  const by = new Map<number, string[]>();
  for (const w of weapons) by.set(w.range, [...(by.get(w.range) ?? []), w.name]);
  return [...by.entries()].sort((a, b) => a[0] - b[0]).map(([range, names]) => ({ name: names.join(', '), range }));
}
