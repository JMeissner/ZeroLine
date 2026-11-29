import { Container, Graphics } from 'pixi.js';
import type { Catalog } from '../bridge/protocol';
import { sameSquad } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { ORDER_LINE, RANGE_RING, SELECTION, SIGHT_RING } from './palette';

/** Line widths and sizes in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 18;
const MARKER_PX = 6;
const REACH_PX = 1;

/**
 * The selected squad: a ring around its centroid, a line to its order's target, and its
 * sight and weapon range circles (from the catalog).
 */
export class OverlayLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();

  constructor(private readonly catalog: Catalog) {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, selected, camera }: Frame): void {
    const g = this.graphics.clear();
    const squad = selected && snapshot?.squads.find((s) => sameSquad(s.ref, selected));
    if (!squad) return;
    const px = 1 / camera.zoom;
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

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
