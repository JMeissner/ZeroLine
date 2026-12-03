// Copy and paste of features, within a map or across maps: the clipboard holds
// `{ "zeroline": "features", "lists": { … } }`. A paste lands centred at the pointer, moved
// by whole cells (buildings and bridges stay on the grid), with fresh ids; a name its list
// has already gets ` 2`, ` 3`, …. Sectors aren't copied: the map's cover can't hold.
import { type Doc, type Feature, type FeatureKey, type Features, LISTS, type ListName, type Point } from './doc';
import { addFeature, featureAt, moved, nextId } from './edits';

const MARK = 'features';

type Clip = { zeroline: typeof MARK; lists: Partial<Record<ListName, Feature[]>> };

/** The clipboard's text for `keys`, and how many were copied and left out (sectors). */
export function clipboardFeatures(doc: Doc, keys: readonly FeatureKey[]): { text: string; count: number; skipped: number } {
  const lists: Partial<Record<ListName, Feature[]>> = {};
  let count = 0;
  let skipped = 0;
  for (const key of keys) {
    const f = featureAt(doc, key);
    if (!f) continue;
    if (key.list === 'sectors') {
      skipped++;
      continue;
    }
    (lists[key.list] ??= []).push(f);
    count++;
  }
  const clip: Clip = { zeroline: MARK, lists };
  return { text: JSON.stringify(clip), count, skipped };
}

/** The points that place a feature, for centring a paste. */
function placeOf(f: Feature): Point[] {
  if ('points' in f) return f.points;
  if ('rect' in f) return [
    [f.rect[0], f.rect[1]],
    [f.rect[0] + f.rect[2], f.rect[1] + f.rect[3]],
  ];
  return [f.at];
}

/** `name`, or `name 2`, `name 3`, … if the list has it. */
function freeName(doc: Doc, list: ListName, name: string): string {
  const names = new Set((doc[list] as Feature[]).map((f) => ('name' in f ? f.name : undefined)));
  if (!names.has(name)) return name;
  const base = name.replace(/ \d+$/, '');
  let n = 2;
  while (names.has(`${base} ${n}`)) n++;
  return `${base} ${n}`;
}

/** The document with the clipboard's features added around `at`, and their keys; or why
 * the clipboard can't be pasted. */
export function pasteFeatures(doc: Doc, text: string, at: Point): { doc: Doc; keys: FeatureKey[] } | string {
  let clip: Clip;
  try {
    clip = JSON.parse(text) as Clip;
  } catch {
    return 'Nothing to paste';
  }
  if (clip?.zeroline !== MARK || typeof clip.lists !== 'object') return 'Nothing to paste';
  const all = LISTS.filter((l) => l !== 'sectors').flatMap((list) => (clip.lists[list] ?? []).map((f) => ({ list, f })));
  if (all.length === 0) return 'Nothing to paste';
  const points = all.flatMap(({ f }) => placeOf(f));
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const centre: Point = [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2];
  const cell = doc.cellSize;
  const by: Point = [Math.round((at[0] - centre[0]) / cell) * cell, Math.round((at[1] - centre[1]) / cell) * cell];
  let next = doc;
  const keys: FeatureKey[] = [];
  for (const { list, f } of all) {
    const id = nextId(next, list);
    const copy = { ...moved(f, by), id } as Features[typeof list];
    if ('name' in copy && typeof copy.name === 'string' && copy.name !== '') copy.name = freeName(next, list, copy.name);
    next = addFeature(next, list, copy);
    keys.push({ list, id });
  }
  return { doc: next, keys };
}
