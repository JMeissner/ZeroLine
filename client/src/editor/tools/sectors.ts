// Splitting and merging sectors. Sectors cover the map exactly once, and both keep it so:
// a split's two pieces share the cut, a merge joins two sectors along the edge they share.
// Each sector keeps exactly one rally point: a piece without one gets one, a merge keeps
// the first sector's.
import type { Flatten, MapPoint, Sector } from '../../bridge/mapSource';
import type { Doc, FeatureKey, Point } from '../doc/doc';
import { addFeature, nextId, removeFeatures, replaceFeature, snapVertex, uniqueName } from '../doc/edits';
import { insideRing, mergeRings, pointInside, splitRing } from './geometry';

/** The outline a sector covers. */
function ring(sector: Sector, flatten: Flatten): Point[] {
  return flatten(sector.points, sector.smooth ?? false, true, sector.corners ?? []);
}

/** The sector whose outline `cut` crosses (the preferred one first), split in two. */
export function splitSector(doc: Doc, cut: readonly Point[], flatten: Flatten, prefer?: string): { doc: Doc; keys: FeatureKey[] } | string {
  const order = [...doc.sectors].sort((a, b) => Number(b.id === prefer) - Number(a.id === prefer));
  for (const sector of order) {
    // A smooth outline is cut as drawn; the pieces keep straight edges.
    const outline = sector.smooth ? ring(sector, flatten) : sector.points;
    const pieces = splitRing(outline, cut);
    if (!pieces) continue;
    const [one, other] = pieces.map((p) => p.map(snapVertex));
    if (!one || !other) continue;
    const id = nextId(doc, 'sectors');
    const kept: Sector = { id: sector.id, name: sector.name, points: one };
    const added: Sector = { id, name: uniqueName(doc, 'sectors', 'Sector'), points: other };
    let next = replaceFeature(doc, 'sectors', kept);
    next = addFeature(next, 'sectors', added);
    next = ensureRally(next, [kept, added], flatten);
    return {
      doc: next,
      keys: [
        { list: 'sectors', id: sector.id },
        { list: 'sectors', id },
      ],
    };
  }
  return 'Draw the cut across a sector, from one edge to another';
}

/** Gives each of `sectors` a rally point if none lies in it. */
function ensureRally(doc: Doc, sectors: readonly Sector[], flatten: Flatten): Doc {
  let next = doc;
  for (const s of sectors) {
    const outline = ring(s, flatten);
    if (next.points.some((p) => p.kind === 'rally' && insideRing(p.at, outline))) continue;
    const rally: MapPoint = { id: nextId(next, 'points'), kind: 'rally', name: `${s.name} rally`, at: snapVertex(pointInside(outline)) };
    next = addFeature(next, 'points', rally);
  }
  return next;
}

/** Two sectors that share an edge, joined into the first; the second's rally and staging
 * points go when the first has its own. */
export function mergeSectors(doc: Doc, firstId: string, secondId: string, flatten: Flatten): Doc | string {
  const first = doc.sectors.find((s) => s.id === firstId);
  const second = doc.sectors.find((s) => s.id === secondId);
  if (!first || !second) return 'Pick two sectors';
  const merged = mergeRings(first.points, second.points);
  if (!merged) return 'Only sectors that share an edge can be merged';
  const firstOutline = ring(first, flatten);
  const secondOutline = ring(second, flatten);
  const extra = (kind: MapPoint['kind']) =>
    doc.points.some((p) => p.kind === kind && insideRing(p.at, firstOutline))
      ? doc.points.filter((p) => p.kind === kind && insideRing(p.at, secondOutline)).map((p) => ({ list: 'points' as const, id: p.id }))
      : [];
  const smooth = first.smooth === true && second.smooth === true;
  const sector: Sector = smooth ? { id: first.id, name: first.name, points: merged, smooth } : { id: first.id, name: first.name, points: merged };
  let next = replaceFeature(doc, 'sectors', sector);
  next = removeFeatures(next, [{ list: 'sectors', id: second.id }, ...extra('rally'), ...extra('staging')]);
  return next;
}
