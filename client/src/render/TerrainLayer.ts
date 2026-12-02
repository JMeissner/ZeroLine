import { BufferImageSource, Container, Graphics, Sprite, Texture } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { DestructibleDef, MapDef, Terrain } from '../bridge/protocol';
import { edges } from './edges';
import type { Frame, Layer } from './Layer';
import {
  BRIDGE,
  BRIDGE_EDGE,
  BUILDING,
  BUILDING_EDGE,
  HILL_CONTOUR,
  ROAD,
  RUBBLE,
  RUBBLE_CHUNKS,
  RUBBLE_EDGE,
} from './palette';
import { roadCover } from './roads';
import { rubbleChunks, type Shade } from './rubble';
import { terrainPixels } from './terrainPixels';

/** Outline widths, in meters. */
const BUILDING_EDGE_M = 0.5;
const BRIDGE_EDGE_M = 0.3;
const RUBBLE_EDGE_M = 0.4;
const RUBBLE_ALPHA = 0.75;

/**
 * The terrain as one texture (one pixel per cell, nearest-neighbour, so it's one draw
 * call and crisp at any zoom), the roads stroked over it as smooth lines (the cells under
 * them drawn as open ground), hill contours, and the bridges and buildings on top. A
 * destructible is redrawn when the snapshot says it was destroyed: a blown bridge isn't
 * drawn (the water under it shows), a destroyed building is drawn as rubble: dust, debris
 * and the stubs of its walls.
 */
export class TerrainLayer implements Layer {
  readonly container = new Container();
  private readonly texture: Texture;
  private readonly structures: Graphics[];
  private readonly destroyed: boolean[];

  constructor(
    private readonly map: MapDef,
    terrain: Grid<Terrain>,
  ) {
    const { cellSize } = map;
    const source = new BufferImageSource({
      resource: terrainPixels(terrain, undefined, roadCover(map)),
      width: terrain.width,
      height: terrain.height,
      format: 'rgba8unorm',
      scaleMode: 'nearest',
    });
    this.texture = new Texture({ source });
    const ground = new Sprite(this.texture);
    ground.scale.set(cellSize);

    const roads = new Graphics();
    for (const road of map.roads ?? []) {
      road.points.forEach((p, i) => (i === 0 ? roads.moveTo(p.x, p.y) : roads.lineTo(p.x, p.y)));
      roads.stroke({ width: road.width, color: ROAD, cap: 'round', join: 'round' });
    }

    const contours = new Graphics();
    const hills = { ...terrain, cells: terrain.cells.map((t) => t === 'hill') };
    for (const s of edges(hills)) {
      contours.moveTo(s.x0 * cellSize, s.y0 * cellSize).lineTo(s.x1 * cellSize, s.y1 * cellSize);
    }
    contours.stroke({ width: 1, color: HILL_CONTOUR, pixelLine: true });

    this.structures = map.destructibles.map((d) => this.drawIntact(new Graphics(), d));
    this.destroyed = map.destructibles.map(() => false);
    this.container.addChild(ground, roads, contours, ...this.structures);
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

  private drawIntact(g: Graphics, d: DestructibleDef): Graphics {
    if (d.kind === 'bridge') {
      return this.rect(g, d).fill(BRIDGE).stroke({ width: BRIDGE_EDGE_M, color: BRIDGE_EDGE, alignment: 1 });
    }
    return this.rect(g, d).fill(BUILDING).stroke({ width: BUILDING_EDGE_M, color: BUILDING_EDGE, alignment: 1 });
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
    this.texture.destroy(true);
  }
}
