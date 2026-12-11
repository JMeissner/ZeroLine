// What the reach layer rings, worked out from the snapshot, the catalog and the marks. Pure,
// so it's tested without Pixi.
import type { Catalog, Vec2 } from '../bridge/protocol';
import { headingOf, sameRef, type Snapshot, type SquadView, sideOf, squadSlotOf } from '../bridge/snapshot';
import { airReach, covered, type RadarCover, radarsOf, structureReach, type UnitReach, unitReach } from '../content/reach';
import type { MarkPlacing, Marks } from './Layer';

/** How strongly it's drawn: faint for each of the player's squads and buildings in prep,
 * firm for the selected one and for what's being placed. */
export type Emphasis = 'faint' | 'firm';

/** Where a squad's weapon reaches, m: all round, or an emplaced gun's wedge `arc` degrees
 * wide toward `toward`. */
export type Fire = { kind: 'round'; range: number } | { kind: 'wedge'; toward: Vec2; arc: number; range: number };

/** One thing's reach around `center`, m: a squad's sight, its fire, and the ground too near
 * for its weapon (0: none); how far an ability's building reaches; how far a tower (an
 * observation post) sees; how far an AA squad reaches into the air (its slant range, the
 * cued one under an own radar; plan M19); or how far an air search radar tracks. */
export type Coverage =
  | { kind: 'squad'; center: Vec2; sight: number; fire: Fire; minRange: number; emphasis: Emphasis }
  | { kind: 'building'; center: Vec2; reach: number; emphasis: Emphasis }
  | { kind: 'tower'; center: Vec2; sight: number; emphasis: Emphasis }
  | { kind: 'air'; center: Vec2; range: number; cued: boolean; emphasis: Emphasis }
  | { kind: 'radar'; center: Vec2; range: number; emphasis: Emphasis };

/**
 * What to ring: in prep, each of the player's squads and of its buildings that reach only
 * so far (an artillery gun), see (an observation post) or track aircraft (an air search
 * radar); later, only the selected one. An AA squad's reach into the air too, the farther
 * one where an own radar covers it. And what's being placed, where it would stand. An emplaced gun's fire is its wedge, the way its soldier faces. A
 * building's ring is left to an ability tool's aim while one is picked, which draws it too.
 */
export function coverage(snapshot: Snapshot | undefined, marks: Marks, catalog: Catalog, cellSize: number): Coverage[] {
  const out: Coverage[] = [];
  const viewer = snapshot?.viewer;
  let radars: RadarCover[] = [];
  if (snapshot && viewer !== undefined && viewer !== 'all') {
    const prep = snapshot.phase === 'prep';
    radars = radarsOf(snapshot.structures, catalog, viewer, cellSize);
    let headings: Map<number, number> | undefined;
    for (const squad of snapshot.squads) {
      const selected = marks.squads.some((r) => sameRef(squad.ref, r));
      if (squad.side !== viewer || (!prep && !selected)) continue;
      const reach = unitReach(catalog, squad.unit);
      if (!reach) continue;
      let toward: Vec2 | undefined;
      if (reach.arc !== undefined) {
        headings ??= agentHeadings(snapshot);
        toward = ahead(squad, headings.get(squad.ref.index & 0xffff));
      }
      out.push(squadCoverage(squad.centroid, reach, toward, selected ? 'firm' : 'faint'));
      const air = airCoverage(catalog, squad.unit, squad.centroid, radars, selected ? 'firm' : 'faint');
      if (air) out.push(air);
    }
    if (!marks.aim) {
      for (const s of snapshot.structures) {
        const selected = sameRef(s.ref, marks.structure);
        if (s.side !== viewer || (!prep && !selected)) continue;
        const { x, y, width, height } = s.area;
        const center = { x: (x + width / 2) * cellSize, y: (y + height / 2) * cellSize };
        const emphasis = selected ? 'firm' : 'faint';
        const sight = catalog.structures[s.def]?.sight;
        if (sight !== undefined) out.push({ kind: 'tower', center, sight, emphasis });
        const reach = structureReach(catalog, s.def);
        if (reach !== undefined) out.push({ kind: 'building', center, reach, emphasis });
        const radar = catalog.structures[s.def]?.radar;
        if (radar) out.push({ kind: 'radar', center, range: radar.range, emphasis });
      }
    }
  }
  if (marks.placing) out.push(...placed(marks.placing, catalog, radars));
  return out;
}

function placed(placing: MarkPlacing, catalog: Catalog, radars: readonly RadarCover[]): Coverage[] {
  if (placing.kind === 'unit') {
    const reach = unitReach(catalog, placing.unit);
    const air = airCoverage(catalog, placing.unit, placing.at, radars, 'firm');
    return [...(reach ? [squadCoverage(placing.at, reach, placing.toward, 'firm')] : []), ...(air ? [air] : [])];
  }
  const def = catalog.structures[placing.structure];
  if (def?.radar) return [{ kind: 'radar', center: placing.at, range: def.radar.range, emphasis: 'firm' }];
  if (def?.sight !== undefined) return [{ kind: 'tower', center: placing.at, sight: def.sight, emphasis: 'firm' }];
  const reach = structureReach(catalog, placing.structure);
  return reach === undefined ? [] : [{ kind: 'building', center: placing.at, reach, emphasis: 'firm' }];
}

/** An AA unit's reach into the air from `center`: its cued range where one of `radars`
 * covers it, else its own. None for a unit that doesn't fire at aircraft. */
function airCoverage(catalog: Catalog, unit: number, center: Vec2, radars: readonly RadarCover[], emphasis: Emphasis): Coverage | undefined {
  const reach = airReach(catalog, unit);
  if (!reach) return undefined;
  const cued = reach.cued > reach.range && covered(radars, center);
  return { kind: 'air', center, range: cued ? reach.cued : reach.range, cued, emphasis };
}

/** A squad that reaches `reach` from `center`; an emplaced gun's fire as its wedge toward
 * `toward`, or all round while it has no way yet. */
function squadCoverage(center: Vec2, reach: UnitReach, toward: Vec2 | undefined, emphasis: Emphasis): Coverage {
  const fire: Fire =
    reach.arc !== undefined && toward !== undefined && (toward.x !== center.x || toward.y !== center.y)
      ? { kind: 'wedge', toward, arc: reach.arc, range: reach.range }
      : { kind: 'round', range: reach.range };
  return { kind: 'squad', center, sight: reach.sight, fire, minRange: reach.minRange, emphasis };
}

/** Per squad slot (the low 16 bits of its ref's index), the heading of one of the viewer's
 * soldiers in it, rad. */
export function agentHeadings(snapshot: Snapshot): Map<number, number> {
  const out = new Map<number, number>();
  const { words, fields, agentCount, viewer } = snapshot;
  for (let i = 0; i < agentCount; i++) {
    const style = words[i * fields.stride + fields.style] ?? 0;
    if (sideOf(style) !== viewer) continue;
    const slot = squadSlotOf(style);
    if (!out.has(slot)) out.set(slot, headingOf(words[i * fields.stride + fields.facing] ?? 0));
  }
  return out;
}

/** A point a meter ahead of the squad, the way `heading` points; none without one. */
function ahead(squad: SquadView, heading: number | undefined): Vec2 | undefined {
  if (heading === undefined) return undefined;
  return { x: squad.centroid.x + Math.cos(heading), y: squad.centroid.y + Math.sin(heading) };
}
