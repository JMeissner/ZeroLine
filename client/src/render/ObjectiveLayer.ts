import { Container, Graphics } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { Catalog, MapDef } from '../bridge/protocol';
import { dashes, pulse } from './intel';
import type { Frame, Layer } from './Layer';
import { KEEP_LINE, WIRE_RING } from './palette';
import { borders } from './territory';

/** Sizes in screen px, constant at every zoom. */
const KEEP_PX = 4;
const DASH_PX = 14;
const GAP_PX = 8;
const RING_PX = 14;
const RING_WIDTH_PX = 4;
/** A wired bridge's ring pulses with this period, ms. */
const PULSE_MS = 900;

/**
 * The objective over the territory: the sectors to keep outlined in a heavy dashed line
 * (their borders with other sectors), and each target bridge, or bridge with work on it,
 * marked with a ring that fills with the viewer's wiring and pulses once wired.
 */
export class ObjectiveLayer implements Layer {
  readonly container = new Container();
  private readonly keep = new Graphics();
  private readonly rings = new Graphics();
  /** The keep sectors' borders, in m. */
  private readonly segments: { x0: number; y0: number; x1: number; y1: number }[] = [];
  private readonly targets: Set<number>;
  private drawnZoom = 0;

  constructor(
    private readonly map: MapDef,
    sectors: Grid<number>,
    catalog: Catalog,
  ) {
    const objective = catalog.mission.objective;
    const keep = new Set(objective?.keep ?? []);
    this.targets = new Set(objective?.bridges ?? []);
    const { cellSize } = map;
    for (const border of borders(sectors)) {
      if (keep.has(border.a) === keep.has(border.b)) continue;
      for (const s of border.segments) {
        this.segments.push({ x0: s.x0 * cellSize, y0: s.y0 * cellSize, x1: s.x1 * cellSize, y1: s.y1 * cellSize });
      }
    }
    this.container.addChild(this.keep, this.rings);
  }

  update({ snapshot, camera }: Frame): void {
    const px = 1 / camera.zoom;
    if (camera.zoom !== this.drawnZoom) {
      this.drawnZoom = camera.zoom;
      const g = this.keep.clear();
      for (const s of this.segments) {
        for (const [a, b] of dashes({ x: s.x0, y: s.y0 }, { x: s.x1, y: s.y1 }, DASH_PX * px, GAP_PX * px)) {
          g.moveTo(a.x, a.y).lineTo(b.x, b.y);
        }
      }
      g.stroke({ width: KEEP_PX * px, color: KEEP_LINE, alpha: 0.85 });
    }
    const g = this.rings.clear();
    const { cellSize } = this.map;
    snapshot?.destructibles.forEach((d, i) => {
      const def = this.map.destructibles[i];
      if (def?.kind !== 'bridge' || d.destroyed || (!this.targets.has(i) && d.wiring === 0)) return;
      const { x, y, width, height } = def.area;
      const cx = (x + width / 2) * cellSize;
      const cy = (y + height / 2) * cellSize;
      const r = RING_PX * px;
      const alpha = d.wiring >= 1 ? pulse(performance.now(), PULSE_MS, 0.4) : 0.9;
      g.circle(cx, cy, r).stroke({ width: RING_WIDTH_PX * px, color: 0x000000, alpha: 0.35 });
      if (d.wiring > 0) {
        // A new path starts at the origin, and arc() joins its start to the pen: move there first,
        // or every ring is tied to the map's top-left corner by a line.
        const from = -Math.PI / 2;
        g.moveTo(cx + r * Math.cos(from), cy + r * Math.sin(from));
        g.arc(cx, cy, r, from, from + 2 * Math.PI * d.wiring).stroke({
          width: RING_WIDTH_PX * px,
          color: WIRE_RING,
          alpha,
        });
      }
    });
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
