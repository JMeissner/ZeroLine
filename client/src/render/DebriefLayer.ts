import { Container, Graphics, Text } from 'pixi.js';
import { decodeSectors } from '../bridge/mapGrid';
import type { MapDef, MissionResult } from '../bridge/protocol';
import { type DebriefMark, debriefMarks } from './debrief';
import { pushArrow } from './IntelLayer';
import type { Frame, Layer } from './Layer';
import { DEBRIEF_LOSS, DEBRIEF_MARK, INTEL, LABEL_HALO } from './palette';

/** Sizes in screen px, constant at every zoom. */
const RING_PX = 9;
const CROSS_PX = 7;
const LINE_PX = 2;
const LABEL_PX = 11;
const LABEL_GAP_PX = 4;
/** A strike's circle, m. */
const STRIKE_M = 20;

/**
 * The debrief's marks over the frozen field (`render/debrief.ts`): drawn only once a result
 * is set, and cleared with it. On top of everything.
 */
export class DebriefLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();
  private readonly labels = new Container();
  private marks: DebriefMark[] = [];
  /** The pushes' labels, beside the staging point on the side away from the arrow (moved
   * with the zoom); `away` is -1 to the west, 1 to the east. */
  private pushLabels: { label: Text; from: { x: number; y: number }; away: number }[] = [];
  private drawnZoom = 0;

  constructor(private readonly map: MapDef) {
    this.container.addChild(this.graphics, this.labels);
  }

  /** The result to draw, or none. */
  setResult(result: MissionResult | undefined): void {
    this.marks = result ? debriefMarks(result, this.map, decodeSectors(this.map)) : [];
    this.drawnZoom = 0;
    for (const child of this.labels.removeChildren()) child.destroy();
    this.pushLabels = [];
    for (const mark of this.marks) {
      if (mark.kind === 'strike') continue;
      const label = new Text({
        text: mark.label,
        anchor: { x: 0, y: 0.5 },
        style: {
          fontFamily: 'system-ui, sans-serif',
          fontSize: LABEL_PX,
          fill: mark.kind === 'lost' ? DEBRIEF_LOSS : DEBRIEF_MARK,
          stroke: { color: LABEL_HALO, width: 3, alpha: 0.85, join: 'round' },
        },
      });
      if (mark.kind === 'push') {
        const away = mark.to.x > mark.from.x ? -1 : 1;
        label.anchor.set(away < 0 ? 1 : 0, 0.5);
        this.pushLabels.push({ label, from: mark.from, away });
      }
      else label.position.set(mark.at.x, mark.at.y);
      this.labels.addChild(label);
    }
  }

  update({ camera }: Frame): void {
    if (camera.zoom === this.drawnZoom) return;
    this.drawnZoom = camera.zoom;
    const px = 1 / camera.zoom;
    const g = this.graphics.clear();
    for (const label of this.labels.children) label.scale.set(px);
    for (const { label, from, away } of this.pushLabels) label.position.set(from.x + away * LABEL_GAP_PX * px, from.y);
    for (const mark of this.marks) {
      switch (mark.kind) {
        case 'broke':
          g.circle(mark.at.x, mark.at.y, RING_PX * px).stroke({ width: LINE_PX * px, color: DEBRIEF_MARK });
          break;
        case 'destroyed': {
          const d = CROSS_PX * px;
          g.moveTo(mark.at.x - d, mark.at.y - d)
            .lineTo(mark.at.x + d, mark.at.y + d)
            .moveTo(mark.at.x + d, mark.at.y - d)
            .lineTo(mark.at.x - d, mark.at.y + d)
            .stroke({ width: LINE_PX * px, color: DEBRIEF_MARK });
          break;
        }
        case 'lost':
          g.circle(mark.at.x, mark.at.y, RING_PX * px).fill({ color: DEBRIEF_LOSS, alpha: 0.85 });
          break;
        case 'push':
          pushArrow(g, mark.from, mark.to, px, { color: INTEL, alpha: 1 });
          break;
        case 'strike':
          g.circle(mark.at.x, mark.at.y, STRIKE_M).stroke({ width: LINE_PX * px, color: INTEL, alpha: 0.35 });
          break;
      }
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
