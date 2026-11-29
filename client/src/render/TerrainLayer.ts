import { BufferImageSource, Container, Graphics, Sprite, Texture } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, Terrain } from '../bridge/protocol';
import { edges } from './edges';
import type { Layer } from './Layer';
import { BRIDGE, BRIDGE_EDGE, BUILDING, BUILDING_EDGE, HILL_CONTOUR } from './palette';
import { terrainPixels } from './terrainPixels';

/** Outline widths, in meters. */
const BUILDING_EDGE_M = 0.5;
const BRIDGE_EDGE_M = 0.3;

/**
 * The terrain as one texture (one pixel per cell, nearest-neighbour, so it's one draw
 * call and crisp at any zoom), hill contours, and the bridges and buildings on top.
 * Static in M2; M3 redraws a destructible when it's destroyed.
 */
export class TerrainLayer implements Layer {
  readonly container = new Container();
  private readonly texture: Texture;

  constructor(map: MapDef, terrain: Grid<Terrain>) {
    const { cellSize } = map;
    const source = new BufferImageSource({
      resource: terrainPixels(terrain),
      width: terrain.width,
      height: terrain.height,
      format: 'rgba8unorm',
      scaleMode: 'nearest',
    });
    this.texture = new Texture({ source });
    const ground = new Sprite(this.texture);
    ground.scale.set(cellSize);

    const contours = new Graphics();
    const hills = { ...terrain, cells: terrain.cells.map((t) => t === 'hill') };
    for (const s of edges(hills)) {
      contours.moveTo(s.x0 * cellSize, s.y0 * cellSize).lineTo(s.x1 * cellSize, s.y1 * cellSize);
    }
    contours.stroke({ width: 1, color: HILL_CONTOUR, pixelLine: true });

    const structures = new Graphics();
    for (const d of map.destructibles) {
      const { x, y, width, height } = d.area;
      structures.rect(x * cellSize, y * cellSize, width * cellSize, height * cellSize);
      if (d.kind === 'bridge') {
        structures.fill(BRIDGE).stroke({ width: BRIDGE_EDGE_M, color: BRIDGE_EDGE, alignment: 1 });
      } else {
        structures.fill(BUILDING).stroke({ width: BUILDING_EDGE_M, color: BUILDING_EDGE, alignment: 1 });
      }
    }

    this.container.addChild(ground, contours, structures);
  }

  update(): void {}

  destroy(): void {
    this.container.destroy({ children: true });
    this.texture.destroy(true);
  }
}
