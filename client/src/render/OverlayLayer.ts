import { Container, Graphics } from 'pixi.js';
import type { MapDef } from '../bridge/protocol';
import { type DestructibleView, type Snapshot, type SquadView, sameSquad } from '../bridge/snapshot';
import { buildBars } from './building';
import { arrowPolygon, dashes } from './intel';
import type { Frame, Layer, MarkShape } from './Layer';
import { BUILD_BAR, BUILD_BAR_BACK, HOLDER_TINT, ORDER_LINE, PREVIEW_BLOCKED, PREVIEW_OK, SELECTION } from './palette';

/** Line widths and sizes in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 18;
const MARKER_PX = 6;
const HELD_PX = 2;
const FULL_PX = 4;
const ARROW_PX = 3;
const HEAD_PX = 12;
const CHEVRON_PX = 10;
/** Engineers' progress bar: its size, and how far over the squad's centroid it sits. */
const BAR_W_PX = 26;
const BAR_H_PX = 5;
const BAR_ABOVE_M = 3;
const BAR_ABOVE_PX = 12;
/** An assault's arrow: red. */
const ASSAULT_ARROW = 0xff5a46;

/**
 * Buildings someone holds: an outline in the holder's color, thicker when full. And each
 * selected squad: a ring around its centroid and a line to where it's really going (its
 * order's target, its building, or the rally point when it falls back); its sight and
 * weapon range are the reach layer's. And the order a right click would give them: an
 * arrow to the pointer (the side's color for an advance, a chevroned red one for an
 * assault), with the bridge outlined for engineers that would wire it, and where a lone
 * squad's zone would go with it. The selection window while it's dragged. Over each squad
 * of engineers at work, a bar for the cell it digs.
 */
export class OverlayLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();

  constructor(private readonly map: MapDef) {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const g = this.graphics.clear();
    const px = 1 / camera.zoom;
    snapshot?.destructibles.forEach((d, i) => this.held(g, d, i, px));
    if (marks.shape?.kind === 'order') this.order(g, marks.shape, px);
    if (snapshot) this.bars(g, snapshot, px);
    for (const ref of marks.squads) {
      const squad = snapshot?.squads.find((s) => sameSquad(s.ref, ref));
      if (squad) this.selected(g, squad, px);
    }
    if (marks.shape?.kind === 'window') this.window(g, marks.shape, px);
  }

  private selected(g: Graphics, squad: SquadView, px: number): void {
    const { centroid, target } = squad;
    g.circle(centroid.x, centroid.y, RING_PX * px).stroke({ width: LINE_PX * px, color: SELECTION });
    if (squad.status === 'holding' || squad.status === 'unknown') return;
    g.moveTo(centroid.x, centroid.y)
      .lineTo(target.x, target.y)
      .stroke({ width: LINE_PX * px, color: ORDER_LINE, alpha: 0.8 });
    g.circle(target.x, target.y, MARKER_PX * px).fill(ORDER_LINE);
  }

  /** The selection window: a light box with a thin edge. */
  private window(g: Graphics, shape: Extract<MarkShape, { kind: 'window' }>, px: number): void {
    const x = Math.min(shape.from.x, shape.to.x);
    const y = Math.min(shape.from.y, shape.to.y);
    const width = Math.abs(shape.to.x - shape.from.x);
    const height = Math.abs(shape.to.y - shape.from.y);
    g.rect(x, y, width, height)
      .fill({ color: SELECTION, alpha: 0.08 })
      .stroke({ width: px, color: SELECTION, alpha: 0.9 });
  }

  /** A small bar over each squad of engineers at work, filling as its cell is dug. */
  private bars(g: Graphics, snapshot: Snapshot, px: number): void {
    const [w, h] = [BAR_W_PX * px, BAR_H_PX * px];
    for (const { at, progress } of buildBars(snapshot, this.map.cellSize)) {
      const x = at.x - w / 2;
      const y = at.y - BAR_ABOVE_M - BAR_ABOVE_PX * px - h;
      g.rect(x, y, w, h).fill({ color: BUILD_BAR_BACK, alpha: 0.75 });
      g.rect(x, y, w * progress, h).fill(BUILD_BAR);
      g.rect(x, y, w, h).stroke({ width: px, color: BUILD_BAR_BACK });
    }
  }

  private order(g: Graphics, shape: Extract<MarkShape, { kind: 'order' }>, px: number): void {
    const { from, to } = shape;
    const color = shape.blocked ? PREVIEW_BLOCKED : shape.order === 'assault' ? ASSAULT_ARROW : PREVIEW_OK;
    if (shape.order === 'send') {
      for (const [a, b] of dashes(from, to, 8 * px, 6 * px)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
      g.stroke({ width: LINE_PX * px, color, alpha: 0.8 });
      return;
    }
    g.poly(arrowPolygon(from, to, ARROW_PX * px, HEAD_PX * px)).fill({ color, alpha: 0.75 });
    if (shape.order === 'assault') {
      // Chevrons along the shaft.
      const length = Math.hypot(to.x - from.x, to.y - from.y);
      const step = 3 * CHEVRON_PX * px;
      for (let s = step; s < length - HEAD_PX * px; s += step) {
        const t = s / length;
        const at = { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t };
        const tip = { x: at.x + ((to.x - from.x) / length) * CHEVRON_PX * px, y: at.y + ((to.y - from.y) / length) * CHEVRON_PX * px };
        g.poly(arrowPolygon(at, tip, (CHEVRON_PX / 2) * px, CHEVRON_PX * px)).fill({ color, alpha: 0.9 });
      }
    }
    const { cellSize } = this.map;
    const bridge = shape.bridge === undefined ? undefined : this.map.destructibles[shape.bridge];
    if (bridge) {
      const { x, y, width, height } = bridge.area;
      g.rect(x * cellSize, y * cellSize, width * cellSize, height * cellSize).stroke({ width: FULL_PX * px, color });
    }
    if (shape.zone) {
      const { x, y, width, height } = shape.zone;
      g.rect(x * cellSize, y * cellSize, width * cellSize, height * cellSize)
        .fill({ color, alpha: 0.12 })
        .stroke({ width: LINE_PX * px, color });
    }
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
