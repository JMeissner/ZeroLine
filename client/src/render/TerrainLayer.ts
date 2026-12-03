import { Container, Graphics } from 'pixi.js';
import type { DestructibleDef, MapDef } from '../bridge/protocol';
import type { MapLook, StructurePaint } from './ground/look';
import { paintFigures, paintGround } from './ground/paint';
import type { Frame, Layer } from './Layer';
import { RUBBLE, RUBBLE_ALPHA, RUBBLE_CHUNKS, RUBBLE_EDGE } from './palette';
import { rubbleChunks, type Shade } from './rubble';

/** A rubble outline's width, in meters. */
const RUBBLE_EDGE_M = 0.4;

/**
 * The map as drawn (plan M11.3a, Decision 5): its ground (areas, lines, contours, roads) from
 * the display list, the bridges and buildings over it in the map's paint, and its labels on
 * top. A destructible is redrawn when the snapshot says it was destroyed: a blown bridge
 * isn't drawn (the water under it shows), a destroyed building is drawn as rubble: dust,
 * debris and the stubs of its walls.
 */
export class TerrainLayer implements Layer {
  readonly container = new Container();
  private readonly structures: Graphics[];
  private readonly destroyed: boolean[];

  constructor(
    private readonly map: MapDef,
    private readonly look: MapLook,
  ) {
    // Not the drawing's own structures: they can't fall.
    this.structures = map.destructibles.map((d) => this.drawIntact(new Graphics(), d));
    this.destroyed = map.destructibles.map(() => false);
    this.container.addChild(paintGround(look.drawing), ...this.structures, paintFigures(look.drawing.labels));
  }

  update({ snapshot }: Frame): void {
    if (!snapshot) return;
    snapshot.destroyed.forEach((destroyed, i) => {
      const graphics = this.structures[i];
      const def = this.map.destructibles[i];
      if (!graphics || !def || this.destroyed[i] === destroyed) return;
      this.destroyed[i] = destroyed;
      graphics.clear();
      if (!destroyed) this.drawIntact(graphics, def);
      else if (def.kind === 'building') this.drawRubble(graphics, def, i);
    });
  }

  private rect(g: Graphics, d: DestructibleDef): Graphics {
    const { cellSize } = this.map;
    const { x, y, width, height } = d.area;
    return g.rect(x * cellSize, y * cellSize, width * cellSize, height * cellSize);
  }

  /** As the map's SVG draws it: the fill, its edge centered on the outline. */
  private drawIntact(g: Graphics, d: DestructibleDef): Graphics {
    const paint: StructurePaint = d.kind === 'bridge' ? this.look.bridges : this.look.buildings;
    const { edge } = paint;
    return this.rect(g, d)
      .fill({ color: paint.fill, alpha: paint.alpha ?? 1 })
      .stroke({ width: edge.width, color: edge.color, alpha: edge.alpha ?? 1, join: 'round' });
  }

  /** A dusty patch strewn with debris, and a broken outline: each side drawn as its two
   * outer thirds. `index` seeds the debris, so each building has its own. */
  private drawRubble(g: Graphics, d: DestructibleDef, index: number): void {
    this.rect(g, d).fill({ color: RUBBLE, alpha: RUBBLE_ALPHA });
    const { cellSize } = this.map;
    const x0 = d.area.x * cellSize;
    const y0 = d.area.y * cellSize;
    const x1 = x0 + d.area.width * cellSize;
    const y1 = y0 + d.area.height * cellSize;
    const chunks = rubbleChunks({ x: x0, y: y0, width: x1 - x0, height: y1 - y0 }, index);
    for (const shade of Object.keys(RUBBLE_CHUNKS) as Shade[]) {
      const mine = chunks.filter((c) => c.shade === shade);
      if (mine.length === 0) continue;
      for (const c of mine) g.poly(c.points, true);
      g.fill(RUBBLE_CHUNKS[shade]);
    }
    const corners: [number, number][] = [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ];
    corners.forEach(([ax, ay], i) => {
      const [bx, by] = corners[(i + 1) % corners.length] ?? [ax, ay];
      const third = (t: number): [number, number] => [ax + (bx - ax) * t, ay + (by - ay) * t];
      const [p1x, p1y] = third(1 / 3);
      const [p2x, p2y] = third(2 / 3);
      g.moveTo(ax, ay).lineTo(p1x, p1y).moveTo(p2x, p2y).lineTo(bx, by);
    });
    g.stroke({ width: RUBBLE_EDGE_M, color: RUBBLE_EDGE });
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
