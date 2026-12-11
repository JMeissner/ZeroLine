import { Container, Graphics } from 'pixi.js';
import { lineCells } from '../bridge/lines';
import type { Catalog, Cell, CellArea, MapDef, Vec2 } from '../bridge/protocol';
import { sameRef, type StructureView } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { buildingOf } from './assets';
import {
  AT_MINES,
  MINES,
  PREVIEW_BLOCKED,
  PREVIEW_OK,
  ROADBLOCK,
  ROADBLOCK_STRIPE,
  SANDBAGS,
  SANDBAGS_EDGE,
  SELECTION,
  SITE,
  TEETH,
  TEETH_EDGE,
  TRENCH,
  TRENCH_RIM,
  WIRE,
} from './palette';

const SELECTED_PX = 2;
/** A minefield's dots: one every this many cells, this big (m); an AT field's are fewer
 * and bigger. */
const MINE_EVERY = 2;
const MINE_RADIUS = 0.45;
const AT_MINE_EVERY = 3;
const AT_MINE_RADIUS = 0.85;
/** Sandbags: a wall this thick (m) down the middle of its cells, of bags this long; the
 * soldiers behind it stand 0.7 m from its middle (`stand` in structures.json), a dot's
 * radius clear of it. */
const SANDBAG_WALL = 0.6;
const SANDBAG_LENGTH = 0.7;
/** Dragon's teeth: two staggered rows of blocks this big (m), one every `TOOTH_EVERY` m. */
const TOOTH = 0.55;
const TOOTH_EVERY = 1.0;
/** Barbed wire: a coil, one loop every `WIRE_LOOP` m, as wide as this share of a cell. */
const WIRE_LOOP = 0.6;
const WIRE_WIDTH = 0.7;

/** How a structure is drawn, by its catalog id. */
export type StructureLook = 'sandbags' | 'roadblock' | 'trench' | 'teeth' | 'wire' | 'mines' | 'atMines' | 'gun' | 'station' | 'post' | 'tower' | 'radar';
type FieldLook = Extract<StructureLook, 'mines' | 'atMines'>;
type BuildingLook = Extract<StructureLook, 'gun' | 'station' | 'post' | 'tower' | 'radar'>;

function isBuilding(look: StructureLook): look is BuildingLook {
  return look === 'gun' || look === 'station' || look === 'post' || look === 'tower' || look === 'radar';
}

export function lookOf(id: string | undefined): StructureLook {
  const building = buildingOf(id);
  if (building) return building;
  switch (id) {
    case 'roadblock':
      return 'roadblock';
    case 'trench':
      return 'trench';
    case 'dragons_teeth':
      return 'teeth';
    case 'barbed_wire':
      return 'wire';
    case 'minefield':
      return 'mines';
    case 'at_mines':
      return 'atMines';
    default:
      return 'sandbags';
  }
}

/** The centers (in cells) of a minefield's dots, one every `every` cells, staggered by row
 * along its long side, so a field turned 90° has the same dots, turned; on a field being
 * laid (`built` of its cells, row by row), only those on laid cells. */
export function mineDots(area: CellArea, every = MINE_EVERY, built = area.width * area.height): { x: number; y: number }[] {
  const turned = area.height > area.width;
  const [long, short] = turned ? [area.height, area.width] : [area.width, area.height];
  const dots: { x: number; y: number }[] = [];
  for (let row = 0; row < short; row += every) {
    for (let along = ((row / every) % 2) * Math.floor(every / 2); along < long; along += every) {
      const [dx, dy] = turned ? [row, along] : [along, row];
      if (dy * area.width + dx < built) dots.push({ x: area.x + dx + 0.5, y: area.y + dy + 0.5 });
    }
  }
  return dots;
}

/** The cells (in order) a structure's piece stands on: a line piece's run of its line, or
 * none for a fixed shape (it fills its area). */
export function pieceCells(s: StructureView): Cell[] {
  if (s.shape.kind !== 'line') return [];
  return lineCells(s.shape.from, s.shape.to).slice(s.shape.first, s.shape.last + 1);
}

/**
 * Structures: sandbags as a thin wall of bags down the middle of its cells (soldiers crouch
 * behind it), a roadblock as a dark bar with stripes, a trench as
 * dug earth between rims, each along its line at any angle; a minefield as a dotted area, an
 * AT field with fewer, bigger dots (the viewer's own only: the sim never sends the enemy's);
 * an ability's building (plan M15) is `AssetLayer`'s. A site engineers are building shows
 * what's built and a faint outline of the rest. The selected one is outlined; a build tool's
 * footprint or line is drawn on top (red where it can't go).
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
      if (!sameRef(s.ref, marks.structure)) continue;
      const cells = pieceCells(s);
      const [a, b] = [cells[0], cells[cells.length - 1]];
      if (a && b) this.outline(g, a, b).stroke({ width: SELECTED_PX * px, color: SELECTION });
      else this.rect(g, s.area).stroke({ width: SELECTED_PX * px, color: SELECTION });
    }
    const shape = marks.shape;
    if (shape?.kind === 'footprint') {
      const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
      this.rect(g, shape.area).fill({ color, alpha: 0.35 }).stroke({ width: SELECTED_PX * px, color });
    } else if (shape?.kind === 'line') {
      const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
      this.outline(g, shape.from, shape.to).fill({ color, alpha: 0.35 }).stroke({ width: SELECTED_PX * px, color });
    }
  }

  private draw(g: Graphics, s: StructureView): void {
    const look = lookOf(this.catalog.structures[s.def]?.id);
    if (look === 'mines' || look === 'atMines') {
      this.drawField(g, look, s);
      return;
    }
    if (isBuilding(look)) return;
    const cells = pieceCells(s);
    const first = cells[0];
    const last = cells[cells.length - 1];
    if (!first || !last || s.shape.kind !== 'line') {
      const { x, y, width, height } = s.area;
      this.drawLine(g, look, this.centre({ x, y }), this.centre({ x: x + width - 1, y: y + height - 1 }), [true, true]);
      return;
    }
    // Along the whole line, so its pieces meet straight; round ends only where the line ends.
    const ends: [boolean, boolean] = [s.shape.first === 0, s.shape.last === lineCells(s.shape.from, s.shape.to).length - 1];
    const a = this.onLine(s, first);
    const b = this.onLine(s, last);
    if (s.built >= cells.length) {
      this.drawLine(g, look, a, b, ends);
      return;
    }
    // A site: what's built in its look, the rest a faint outline of where it goes.
    const next = cells[s.built];
    if (next) this.strip(g, this.onLine(s, next), b).fill({ color: SITE, alpha: 0.18 }).stroke({ width: 0.3, color: SITE, alpha: 0.7 });
    const done = cells[s.built - 1];
    if (done) this.drawLine(g, look, a, this.onLine(s, done), [ends[0], false]);
  }

  /** A minefield: its dots, and its edge; one engineers are laying shows the mines laid so
   * far and a faint outline of the rest. */
  private drawField(g: Graphics, look: FieldLook, s: StructureView): void {
    const cs = this.map.cellSize;
    const [every, radius, color] = look === 'atMines' ? [AT_MINE_EVERY, AT_MINE_RADIUS, AT_MINES] : [MINE_EVERY, MINE_RADIUS, MINES];
    const cells = s.area.width * s.area.height;
    const laying = s.built < cells;
    for (const d of mineDots(s.area, every, s.built)) g.circle(d.x * cs, d.y * cs, radius).fill(color);
    if (laying) this.rect(g, s.area).fill({ color: SITE, alpha: 0.18 }).stroke({ width: 0.3, color: SITE, alpha: 0.7 });
    else this.rect(g, s.area).stroke({ width: 0.3, color, alpha: 0.6 });
  }

  /** A line structure in its look, from `a` to `b` (cell centres on its line, m); `caps`:
   * whether each end is the end of the whole line (a trench rounds it off). */
  private drawLine(g: Graphics, look: Exclude<StructureLook, FieldLook | BuildingLook>, a: Vec2, b: Vec2, caps: [boolean, boolean]): void {
    const cs = this.map.cellSize;
    switch (look) {
      case 'sandbags': {
        this.strip(g, a, b, SANDBAG_WALL / 2).fill(SANDBAGS).stroke({ width: 0.15, color: SANDBAGS_EDGE });
        // A seam between each two bags, along the wall from half a cell before `a`.
        const span = Math.hypot(b.x - a.x, b.y - a.y);
        const [ux, uy] = span > 0 ? [(b.x - a.x) / span, (b.y - a.y) / span] : [1, 0];
        const length = span + cs;
        const h = SANDBAG_WALL / 2;
        const bags = Math.max(1, Math.round(length / SANDBAG_LENGTH));
        for (let i = 1; i < bags; i++) {
          const d = (i * length) / bags - cs / 2;
          const c = { x: a.x + ux * d, y: a.y + uy * d };
          g.moveTo(c.x - uy * h, c.y + ux * h).lineTo(c.x + uy * h, c.y - ux * h);
        }
        g.stroke({ width: 0.08, color: SANDBAGS_EDGE });
        break;
      }
      case 'trench':
        // Dug earth between light rims; a line's ends rounded, so joints read as one trench.
        this.strip(g, a, b).fill(TRENCH).stroke({ width: 0.4, color: TRENCH_RIM });
        if (caps[0]) g.circle(a.x, a.y, cs * 0.5).fill(TRENCH);
        if (caps[1]) g.circle(b.x, b.y, cs * 0.5).fill(TRENCH);
        break;
      case 'teeth': {
        // Two rows of blocks either side of the line's middle, the second row offset.
        const length = Math.hypot(b.x - a.x, b.y - a.y) + cs;
        const [ux, uy] = length > cs ? [(b.x - a.x) / (length - cs), (b.y - a.y) / (length - cs)] : [1, 0];
        const h = TOOTH / 2;
        for (const [row, offset] of [[-0.22, 0], [0.22, TOOTH_EVERY / 2]] as const) {
          for (let d = offset + TOOTH_EVERY / 2; d < length; d += TOOTH_EVERY) {
            const along = d - cs / 2;
            const c = { x: a.x + ux * along - uy * row * cs, y: a.y + uy * along + ux * row * cs };
            g.poly([c.x - h, c.y - h, c.x + h, c.y - h, c.x + h, c.y + h, c.x - h, c.y + h]);
          }
        }
        g.fill(TEETH).stroke({ width: 0.1, color: TEETH_EDGE });
        break;
      }
      case 'wire': {
        // A coil: a zig-zag from side to side along the line's whole length.
        const length = Math.hypot(b.x - a.x, b.y - a.y) + cs;
        const [ux, uy] = length > cs ? [(b.x - a.x) / (length - cs), (b.y - a.y) / (length - cs)] : [1, 0];
        const h = (cs * WIRE_WIDTH) / 2;
        const loops = Math.max(2, Math.round(length / WIRE_LOOP));
        for (let i = 0; i <= loops; i++) {
          const along = (i * length) / loops - cs / 2;
          const side = i % 2 === 0 ? h : -h;
          const p = { x: a.x + ux * along - uy * side, y: a.y + uy * along + ux * side };
          if (i === 0) g.moveTo(p.x, p.y);
          else g.lineTo(p.x, p.y);
        }
        g.stroke({ width: 0.12, color: WIRE });
        break;
      }
      case 'roadblock': {
        this.strip(g, a, b).fill(ROADBLOCK);
        // A stripe across every other cell of length.
        const length = Math.hypot(b.x - a.x, b.y - a.y);
        const [ux, uy] = length > 0 ? [(b.x - a.x) / length, (b.y - a.y) / length] : [1, 0];
        for (let d = 0; d <= length + 1e-6; d += 2 * cs) {
          const c = { x: a.x + ux * d, y: a.y + uy * d };
          const h = cs / 2;
          g.poly([
            c.x - ux * h - uy * h, c.y - uy * h + ux * h,
            c.x + ux * h - uy * h, c.y + uy * h + ux * h,
            c.x + ux * h + uy * h, c.y + uy * h - ux * h,
            c.x - ux * h + uy * h, c.y - uy * h - ux * h,
          ]).fill({ color: ROADBLOCK_STRIPE, alpha: 0.8 });
        }
        break;
      }
    }
  }

  /** The centre of `cell`, m. */
  private centre(cell: Cell): Vec2 {
    const cs = this.map.cellSize;
    return { x: (cell.x + 0.5) * cs, y: (cell.y + 0.5) * cs };
  }

  /** Where `cell` of a line piece falls on its whole line (m): its centre, put onto the
   * straight line between the line's end cells. */
  private onLine(s: StructureView, cell: Cell): Vec2 {
    const c = this.centre(cell);
    if (s.shape.kind !== 'line') return c;
    const p = this.centre(s.shape.from);
    const q = this.centre(s.shape.to);
    const [dx, dy] = [q.x - p.x, q.y - p.y];
    const length2 = dx * dx + dy * dy;
    if (length2 === 0) return c;
    const t = ((c.x - p.x) * dx + (c.y - p.y) * dy) / length2;
    return { x: p.x + dx * t, y: p.y + dy * t };
  }

  /** The strip one cell wide from the cell `a` to the cell `b`, both whole. */
  private outline(g: Graphics, a: Cell, b: Cell): Graphics {
    return this.strip(g, this.centre(a), this.centre(b));
  }

  /** The strip from `a` to `b` (m), out past each by half a cell; `across` m to each side
   * of the line (half a cell: one cell wide). */
  private strip(g: Graphics, a: Vec2, b: Vec2, across = this.map.cellSize / 2): Graphics {
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const [ux, uy] = length > 0 ? [(b.x - a.x) / length, (b.y - a.y) / length] : [1, 0];
    const h = this.map.cellSize / 2;
    const w = across;
    return g.poly([
      a.x - ux * h - uy * w, a.y - uy * h + ux * w,
      b.x + ux * h - uy * w, b.y + uy * h + ux * w,
      b.x + ux * h + uy * w, b.y + uy * h - ux * w,
      a.x - ux * h + uy * w, a.y - uy * h - ux * w,
    ]);
  }

  private rect(g: Graphics, a: CellArea): Graphics {
    const s = this.map.cellSize;
    return g.rect(a.x * s, a.y * s, a.width * s, a.height * s);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
