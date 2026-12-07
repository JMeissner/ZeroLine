// Engineers at work: a small bar over each squad that's building, filling as the cell it digs
// is done. Pure, so it's tested without Pixi; OverlayLayer draws the bars.
import { lineCells } from '../bridge/lines';
import type { Vec2 } from '../bridge/protocol';
import type { Snapshot, StructureView } from '../bridge/snapshot';

/** A squad's bar: over its centroid (m), how far its cell has come (0–1). */
export type BuildBar = { at: Vec2; progress: number };

/**
 * One bar per squad whose status is `building`: the progress of the site cell it heads for
 * (its order's target is that cell's centre). A cell on a joint can be a cell off the site's
 * own next one, so the nearest next cell within `cellSize × 1.5` counts.
 */
export function buildBars(snapshot: Pick<Snapshot, 'squads' | 'structures'>, cellSize: number): BuildBar[] {
  const bars: BuildBar[] = [];
  for (const squad of snapshot.squads) {
    if (squad.status !== 'building') continue;
    let best: { distance: number; progress: number } | undefined;
    for (const s of snapshot.structures) {
      if (s.side !== squad.side) continue;
      const next = nextCell(s);
      if (!next) continue;
      const centre = { x: (next.x + 0.5) * cellSize, y: (next.y + 0.5) * cellSize };
      const distance = Math.hypot(centre.x - squad.target.x, centre.y - squad.target.y);
      if (distance <= cellSize * 1.5 && (!best || distance < best.distance)) best = { distance, progress: s.progress };
    }
    if (best) bars.push({ at: squad.centroid, progress: best.progress });
  }
  return bars;
}

/** A site's next cell to build, if it's a site. */
function nextCell(s: StructureView): { x: number; y: number } | undefined {
  if (s.shape.kind !== 'line') return undefined;
  const cells = lineCells(s.shape.from, s.shape.to).slice(s.shape.first, s.shape.last + 1);
  return s.built < cells.length ? cells[s.built] : undefined;
}
