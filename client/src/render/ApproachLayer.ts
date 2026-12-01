import { Container, Graphics, Text } from 'pixi.js';
import { type Approach, approachPolygon } from './approach';
import type { Frame, Layer } from './Layer';
import { APPROACH, APPROACH_HALO, APPROACH_LABEL } from './palette';

/** Sizes in screen px, constant at every zoom. */
const WIDTH_PX = 9;
const HEAD_PX = 24;
const LABEL_PX = 12;

/**
 * The enemy's approaches in the briefing and prep (plan M11.1, Decision 9): a solid arrow
 * in the attacker's color per entry the first wave uses, no halo or stroke, with the road's
 * name at its tail (ink on a light halo, so it reads on any ground). Drawn over the fog.
 * Gone once the assault starts (the intel arrows take over).
 */
export class ApproachLayer implements Layer {
  readonly container = new Container();
  private readonly arrows = new Graphics();
  private readonly labels = new Container();
  private approaches: readonly Approach[] = [];
  private drawnZoom = 0;

  constructor(
    approaches: readonly Approach[],
    private readonly mapWidth: number,
  ) {
    this.container.addChild(this.arrows, this.labels);
    this.container.visible = false;
    this.set(approaches);
  }

  /** New approaches (a new mission on the same map). */
  set(approaches: readonly Approach[]): void {
    this.approaches = approaches;
    this.drawnZoom = 0;
    for (const child of this.labels.removeChildren()) child.destroy();
    for (const a of approaches) {
      const east = a.from.x > this.mapWidth / 2;
      const label = new Text({
        text: a.label,
        anchor: { x: east ? 1 : 0, y: 1.3 },
        style: {
          fontFamily: 'Barlow, system-ui, sans-serif',
          fontSize: LABEL_PX,
          fontWeight: '600',
          fill: APPROACH_LABEL,
          stroke: { color: APPROACH_HALO, width: 3, join: 'round' },
        },
      });
      label.position.set(a.from.x, a.from.y);
      this.labels.addChild(label);
    }
  }

  update({ snapshot, camera }: Frame): void {
    const prep = snapshot?.phase === 'prep';
    this.container.visible = prep;
    if (!prep || camera.zoom === this.drawnZoom) return;
    this.drawnZoom = camera.zoom;
    const px = 1 / camera.zoom;
    const g = this.arrows.clear();
    for (const a of this.approaches) g.poly(approachPolygon(a, WIDTH_PX * px, HEAD_PX * px)).fill({ color: APPROACH, alpha: 1 });
    for (const label of this.labels.children) label.scale.set(px);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
