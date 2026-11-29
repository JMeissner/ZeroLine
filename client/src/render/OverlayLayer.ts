import { Container, Graphics } from 'pixi.js';
import { sameSquad } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { ORDER_LINE, SELECTION } from './palette';

/** Line widths and sizes in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 18;
const MARKER_PX = 6;

/** The selected squad: a ring around its centroid and a line to its order's target. */
export class OverlayLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();

  constructor() {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, selected, camera }: Frame): void {
    const g = this.graphics.clear();
    const squad = selected && snapshot?.squads.find((s) => sameSquad(s.ref, selected));
    if (!squad) return;
    const px = 1 / camera.zoom;
    const { centroid, target } = squad;
    g.circle(centroid.x, centroid.y, RING_PX * px).stroke({ width: LINE_PX * px, color: SELECTION });
    if (squad.status === 'holding') return;
    g.moveTo(centroid.x, centroid.y)
      .lineTo(target.x, target.y)
      .stroke({ width: LINE_PX * px, color: ORDER_LINE, alpha: 0.8 });
    g.circle(target.x, target.y, MARKER_PX * px).fill(ORDER_LINE);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
