import { Container, Graphics } from 'pixi.js';
import type { Catalog, MapDef } from '../bridge/protocol';
import { type DestructibleView, sameSquad } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { HOLDER_TINT, ORDER_LINE, RANGE_RING, SELECTION, SIGHT_RING } from './palette';

/** Line widths and sizes in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 18;
const MARKER_PX = 6;
const REACH_PX = 1;
const HELD_PX = 2;
const FULL_PX = 4;

/**
 * Buildings someone holds: an outline in the holder's color, thicker when full. And the
 * selected squad: a ring around its centroid, a line to where it's really going (its
 * order's target, its building, or the rally point when it falls back), and its sight and
 * weapon range circles (from the catalog).
 */
export class OverlayLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();

  constructor(
    private readonly catalog: Catalog,
    private readonly map: MapDef,
  ) {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const selected = marks.squad;
    const g = this.graphics.clear();
    const px = 1 / camera.zoom;
    snapshot?.destructibles.forEach((d, i) => this.held(g, d, i, px));
    const squad = selected && snapshot?.squads.find((s) => sameSquad(s.ref, selected));
    if (!squad) return;
    const { centroid, target } = squad;
    const unit = this.catalog.units[squad.unit];
    const range = unit && this.catalog.weapons[unit.weapon]?.range;
    if (unit) g.circle(centroid.x, centroid.y, unit.sight).stroke({ width: REACH_PX * px, color: SIGHT_RING, alpha: 0.6 });
    if (range) g.circle(centroid.x, centroid.y, range).stroke({ width: REACH_PX * px, color: RANGE_RING, alpha: 0.8 });
    g.circle(centroid.x, centroid.y, RING_PX * px).stroke({ width: LINE_PX * px, color: SELECTION });
    if (squad.status === 'holding' || squad.status === 'unknown') return;
    g.moveTo(centroid.x, centroid.y)
      .lineTo(target.x, target.y)
      .stroke({ width: LINE_PX * px, color: ORDER_LINE, alpha: 0.8 });
    g.circle(target.x, target.y, MARKER_PX * px).fill(ORDER_LINE);
  }

  private held(g: Graphics, d: DestructibleView, index: number, px: number): void {
    const def = this.map.destructibles[index];
    if (d.destroyed || d.holder === undefined || def?.kind !== 'building') return;
    const { cellSize } = this.map;
    const { x, y, width, height } = def.area;
    const full = d.seated >= def.capacity;
    g.rect(x * cellSize, y * cellSize, width * cellSize, height * cellSize).stroke({
      width: (full ? FULL_PX : HELD_PX) * px,
      color: HOLDER_TINT[d.holder],
    });
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
