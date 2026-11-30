import { Container, Graphics } from 'pixi.js';
import type { Catalog, CellArea, MapDef } from '../bridge/protocol';
import { sameRef, type StructureView } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import {
  MINES,
  PREVIEW_BLOCKED,
  PREVIEW_OK,
  ROADBLOCK,
  ROADBLOCK_STRIPE,
  SANDBAGS,
  SANDBAGS_EDGE,
  SELECTION,
} from './palette';

const SELECTED_PX = 2;
/** A minefield's dots: one every this many cells, this big (m). */
const MINE_EVERY = 2;
const MINE_RADIUS = 0.45;

/** How a structure is drawn, by its catalog id. */
export type StructureLook = 'sandbags' | 'roadblock' | 'mines';

export function lookOf(id: string | undefined): StructureLook {
  return id === 'roadblock' ? 'roadblock' : id === 'minefield' ? 'mines' : 'sandbags';
}

/** The centers (in cells) of a minefield's dots. */
export function mineDots(area: CellArea): { x: number; y: number }[] {
  const dots: { x: number; y: number }[] = [];
  for (let y = area.y; y < area.y + area.height; y += MINE_EVERY) {
    for (let x = area.x + ((y - area.y) / MINE_EVERY) % 2; x < area.x + area.width; x += MINE_EVERY) {
      dots.push({ x: x + 0.5, y: y + 0.5 });
    }
  }
  return dots;
}

/**
 * Structures: sandbags as a brown strip, a roadblock as a dark bar with stripes, a
 * minefield as a dotted area (the viewer's own only: the sim never sends the enemy's). The
 * selected one is outlined; a build tool's footprint is drawn on top (red where it can't go).
 */
export class StructureLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();

  constructor(
    private readonly map: MapDef,
    private readonly catalog: Catalog,
  ) {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const g = this.graphics.clear();
    const px = 1 / camera.zoom;
    for (const s of snapshot?.structures ?? []) {
      this.draw(g, s);
      if (sameRef(s.ref, marks.structure)) this.rect(g, s.area).stroke({ width: SELECTED_PX * px, color: SELECTION });
    }
    const shape = marks.shape;
    if (shape?.kind === 'footprint') {
      const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
      this.rect(g, shape.area).fill({ color, alpha: 0.35 }).stroke({ width: SELECTED_PX * px, color });
    }
  }

  private draw(g: Graphics, s: StructureView): void {
    const cs = this.map.cellSize;
    switch (lookOf(this.catalog.structures[s.def]?.id)) {
      case 'sandbags':
        this.rect(g, s.area).fill(SANDBAGS).stroke({ width: 0.3, color: SANDBAGS_EDGE });
        break;
      case 'roadblock': {
        this.rect(g, s.area).fill(ROADBLOCK);
        const { x, y, width, height } = s.area;
        const long = width >= height;
        const cells = long ? width : height;
        for (let i = 0; i < cells; i += 2) {
          const sx = long ? x + i : x;
          const sy = long ? y : y + i;
          g.rect(sx * cs, sy * cs, (long ? 1 : width) * cs, (long ? height : 1) * cs).fill({ color: ROADBLOCK_STRIPE, alpha: 0.8 });
        }
        break;
      }
      case 'mines':
        for (const d of mineDots(s.area)) g.circle(d.x * cs, d.y * cs, MINE_RADIUS).fill(MINES);
        this.rect(g, s.area).stroke({ width: 0.3, color: MINES, alpha: 0.6 });
        break;
    }
  }

  private rect(g: Graphics, a: CellArea): Graphics {
    const s = this.map.cellSize;
    return g.rect(a.x * s, a.y * s, a.width * s, a.height * s);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
