import { Container, Graphics } from 'pixi.js';
import type { TickEvents } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { dashes } from './ground/dashes';
import type { Frame, Layer } from './Layer';
import { SIDE_TINT } from './palette';
import { Recruits, type Way } from './recruits';

/** The dashed way: its dashes, gaps and width, screen px. */
const DASH_PX = [9, 7] as const;
const WAY_PX = 1.6;
/** The ring where a squad appears: from and to this far out, screen px, and its width. */
const RING_PX = { from: 6, to: 34, width: 3 } as const;

/**
 * Squads bought during the assault (plan M24): a ring spreads where each appears, in its
 * side's color, and a dashed line runs from there to where it's going until it's there
 * (`recruits.ts`).
 */
export class RecruitLayer implements Layer {
  readonly container = new Container();
  private readonly lines = new Graphics();
  private readonly rings = new Graphics();
  private readonly recruits = new Recruits();
  private latest: Snapshot | undefined;
  private ways: Way[] = [];

  constructor() {
    this.container.addChild(this.lines, this.rings);
  }

  addEvents(events: readonly TickEvents[]): void {
    this.recruits.addEvents(events, performance.now());
  }

  update({ snapshot, camera, time }: Frame): void {
    const px = 1 / camera.zoom;
    if (snapshot && snapshot !== this.latest) {
      this.latest = snapshot;
      this.ways = this.recruits.ways(snapshot);
    }
    const lines = this.lines.clear();
    for (const { from, to, side } of this.ways) {
      const pattern = DASH_PX.map((v) => v * px);
      for (const dash of dashes([[from.x, from.y], [to.x, to.y]], false, pattern)) {
        dash.forEach(([x, y], i) => (i === 0 ? lines.moveTo(x, y) : lines.lineTo(x, y)));
      }
      lines.stroke({ width: WAY_PX * px, color: SIDE_TINT[side], alpha: 0.7 });
    }
    const rings = this.rings.clear();
    for (const { ring, t } of this.recruits.pulses(time.nowMs)) {
      const radius = (RING_PX.from + (RING_PX.to - RING_PX.from) * t) * px;
      rings.circle(ring.at.x, ring.at.y, radius).stroke({ width: RING_PX.width * px, color: SIDE_TINT[ring.side], alpha: 1 - t });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
