import { Container, Graphics } from 'pixi.js';
import type { Catalog } from '../bridge/protocol';
import type { EffectView, StrikeView } from '../bridge/snapshot';
import { arrowPolygon } from './intel';
import type { Frame, Layer, MarkShape } from './Layer';
import { PREVIEW_BLOCKED, PREVIEW_OK, REVEAL_ALPHA, STRIKE_FILL_ALPHA, STRIKE_TINT } from './palette';
import { closingRadius, corners, corridorPolygon, dashedArcs, dashedPath } from './strikes';

/** The simulation's fixed rate: the catalog's warning is in seconds. */
const TICKS_PER_SECOND = 20;
/** Line widths in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 1.5;
const REVEAL_PX = 1;
/** A waiting circle's dashes; a corridor's dashes and gaps, m. */
const CIRCLE_DASHES = 24;
const DASH_M = 6;
const GAP_M = 4;
/** The arrow at a line's end, m. */
const ARROW_HEAD = 12;

/**
 * Abilities in flight (plan M9, Decision 9), from the snapshot: an area's warning circle in
 * the caster's side color, dashed while it waits, with a ring closing from the circle to
 * its center until the first impact, then a faint fill until the strike ends; a line's
 * corridor the same way, its closing ring a narrowing band, with an arrow at its end. The
 * viewer's reveals as a thin circle while they last. And an ability tool's circle or
 * corridor under the pointer. Over the dots, under the effects.
 */
export class StrikeLayer implements Layer {
  readonly container = new Container();
  private readonly g = new Graphics();
  /** How many strikes the last frame drew (the canvas's `data-strikes`, for the e2e tests). */
  drawn = 0;

  constructor(private readonly catalog: Catalog) {
    this.container.addChild(this.g);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const g = this.g.clear();
    const px = 1 / camera.zoom;
    for (const e of snapshot?.effects ?? []) this.reveal(g, e, px);
    const strikes = snapshot?.strikes ?? [];
    for (const s of strikes) this.strike(g, s, px);
    this.drawn = strikes.length;
    if (marks.shape) this.preview(g, marks.shape, px);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  private strike(g: Graphics, s: StrikeView, px: number): void {
    const ability = this.catalog.abilities[s.def];
    if (!ability) return;
    const color = STRIKE_TINT[s.side];
    const waiting = s.firstInTicks > 0;
    const warning = ability.warning * TICKS_PER_SECOND;
    if (ability.target.kind === 'area') {
      const { radius } = ability.target;
      const { x, y } = s.from;
      if (waiting) {
        for (const [a, b] of dashedArcs(CIRCLE_DASHES)) {
          g.moveTo(x + Math.cos(a) * radius, y + Math.sin(a) * radius).arc(x, y, radius, a, b);
        }
        g.stroke({ width: LINE_PX * px, color });
        g.circle(x, y, closingRadius(radius, s.firstInTicks, warning)).stroke({ width: RING_PX * px, color, alpha: 0.8 });
      } else {
        g.circle(x, y, radius).fill({ color, alpha: STRIKE_FILL_ALPHA }).stroke({ width: LINE_PX * px, color, alpha: 0.6 });
      }
      return;
    }
    const { width } = ability.target;
    const polygon = corridorPolygon(s.from, s.to, width);
    if (polygon.length === 0) return;
    if (waiting) {
      for (const [a, b] of dashedPath(corners(polygon), DASH_M, GAP_M, true)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
      g.stroke({ width: LINE_PX * px, color });
      const band = corridorPolygon(s.from, s.to, closingRadius(width, s.firstInTicks, warning));
      if (band.length > 0) g.poly(band).stroke({ width: RING_PX * px, color, alpha: 0.8 });
    } else {
      g.poly(polygon).fill({ color, alpha: STRIKE_FILL_ALPHA }).stroke({ width: LINE_PX * px, color, alpha: 0.6 });
    }
    const length = Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y);
    const t = Math.max(0, (length - ARROW_HEAD) / length);
    const neck = { x: s.from.x + (s.to.x - s.from.x) * t, y: s.from.y + (s.to.y - s.from.y) * t };
    g.poly(arrowPolygon(neck, s.to, width / 2, ARROW_HEAD)).fill({ color, alpha: 0.8 });
  }

  private reveal(g: Graphics, e: EffectView, px: number): void {
    g.circle(e.at.x, e.at.y, e.radius).stroke({ width: REVEAL_PX * px, color: STRIKE_TINT[e.side], alpha: REVEAL_ALPHA });
  }

  private preview(g: Graphics, shape: MarkShape, px: number): void {
    const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
    if (shape.kind === 'circle') {
      g.circle(shape.center.x, shape.center.y, shape.radius)
        .fill({ color, alpha: 0.12 })
        .stroke({ width: LINE_PX * px, color });
    } else if (shape.kind === 'corridor') {
      const polygon = corridorPolygon(shape.from, shape.to, shape.width);
      if (polygon.length > 0) g.poly(polygon).fill({ color, alpha: 0.12 }).stroke({ width: LINE_PX * px, color });
    }
  }
}
