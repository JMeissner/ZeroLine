import { Container, Graphics } from 'pixi.js';
import { lineCells } from '../bridge/lines';
import type { Catalog, Cell, CellArea, MapDef, Vec2 } from '../bridge/protocol';
import { sameRef, type StructureView } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { assetRules, ammoPips, reloadLeft, type AssetRules } from './assets';
import {
  AMMO_FULL,
  AMMO_SPENT,
  AT_MINES,
  MINES,
  POST,
  POST_EDGE,
  POST_MARK,
  RELOAD_RING,
  PREVIEW_BLOCKED,
  PREVIEW_OK,
  ROADBLOCK,
  ROADBLOCK_STRIPE,
  SANDBAGS,
  SANDBAGS_EDGE,
  SELECTION,
  SITE,
  TRENCH,
  TRENCH_RIM,
} from './palette';

const SELECTED_PX = 2;
/** A minefield's dots: one every this many cells, this big (m); an AT field's are fewer
 * and bigger. */
const MINE_EVERY = 2;
const MINE_RADIUS = 0.45;
const AT_MINE_EVERY = 3;
const AT_MINE_RADIUS = 0.85;

/** An ability's building: its reload ring and ammo pips, screen px. */
const RING_PX = 2.5;
const PIP_PX = 2.2;

/** How a structure is drawn, by its catalog id. */
export type StructureLook = 'sandbags' | 'roadblock' | 'trench' | 'mines' | 'atMines' | 'gun' | 'station' | 'post';
type FieldLook = Extract<StructureLook, 'mines' | 'atMines'>;
type BuildingLook = Extract<StructureLook, 'gun' | 'station' | 'post'>;

function isBuilding(look: StructureLook): look is BuildingLook {
  return look === 'gun' || look === 'station' || look === 'post';
}

export function lookOf(id: string | undefined): StructureLook {
  switch (id) {
    case 'artillery_gun':
      return 'gun';
    case 'drone_station':
      return 'station';
    case 'air_control_post':
      return 'post';
    case 'roadblock':
      return 'roadblock';
    case 'trench':
      return 'trench';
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
 * Structures: sandbags as a brown strip, a roadblock as a dark bar with stripes, a trench as
 * dug earth between rims, each along its line at any angle; a minefield as a dotted area, an
 * AT field with fewer, bigger dots (the viewer's own only: the sim never sends the enemy's);
 * an ability's building (plan M15) as a pad with its mark (a gun's barrel, a drone's rotors, a
 * post's mast), and on the viewer's own a ring that empties while it reloads and a pip per
 * round of ammo. A site engineers are building shows
 * what's built and a faint outline of the rest. The selected one is outlined; a build tool's
 * footprint or line is drawn on top (red where it can't go).
 */
export class StructureLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();
  private readonly rules: Map<number, AssetRules>;

  constructor(
    private readonly map: MapDef,
    private readonly catalog: Catalog,
  ) {
    this.container.addChild(this.graphics);
    this.rules = assetRules(catalog);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const g = this.graphics.clear();
    const px = 1 / camera.zoom;
    for (const s of snapshot?.structures ?? []) {
      this.draw(g, s, px);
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

  private draw(g: Graphics, s: StructureView, px: number): void {
    const look = lookOf(this.catalog.structures[s.def]?.id);
    if (look === 'mines' || look === 'atMines') {
      this.drawField(g, look, s);
      return;
    }
    if (isBuilding(look)) {
      this.drawBuilding(g, look, s, px);
      return;
    }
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

  /** An ability's building: its pad and mark; a site its outline, darker as it's built; the
   * viewer's own its reload ring and ammo pips. */
  private drawBuilding(g: Graphics, look: BuildingLook, s: StructureView, px: number): void {
    const cs = this.map.cellSize;
    const { x, y, width, height } = s.area;
    const c = { x: (x + width / 2) * cs, y: (y + height / 2) * cs };
    const size = Math.min(width, height) * cs;
    const cells = width * height;
    if (s.built < cells) {
      this.rect(g, s.area)
        .fill({ color: POST, alpha: 0.15 + 0.5 * (s.built / cells) })
        .stroke({ width: 0.3, color: SITE, alpha: 0.7 });
      return;
    }
    const empty = s.asset?.ammo === 0;
    this.rect(g, s.area).fill(POST).stroke({ width: 0.35, color: POST_EDGE });
    const mark = { color: POST_MARK, alpha: empty ? 0.4 : 1 };
    const r = size * 0.3;
    switch (look) {
      case 'gun':
        g.circle(c.x, c.y, r).stroke({ width: 0.35, ...mark });
        g.moveTo(c.x, c.y).lineTo(c.x + r * 1.5, c.y - r * 1.5).stroke({ width: 0.6, ...mark });
        break;
      case 'station':
        for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]] as const) g.circle(c.x + dx * r * 0.7, c.y + dy * r * 0.7, r * 0.45).stroke({ width: 0.25, ...mark });
        g.moveTo(c.x - r * 0.7, c.y - r * 0.7).lineTo(c.x + r * 0.7, c.y + r * 0.7).moveTo(c.x + r * 0.7, c.y - r * 0.7).lineTo(c.x - r * 0.7, c.y + r * 0.7).stroke({ width: 0.25, ...mark });
        break;
      case 'post':
        g.circle(c.x, c.y, r).stroke({ width: 0.3, ...mark });
        g.circle(c.x, c.y, r * 0.45).stroke({ width: 0.3, ...mark });
        g.moveTo(c.x, c.y).lineTo(c.x, c.y - r * 1.6).stroke({ width: 0.3, ...mark });
        break;
    }
    const rules = this.rules.get(s.def);
    if (!s.asset || !rules) return;
    const left = reloadLeft(s.asset.readyInTicks, rules.reloadTicks);
    if (left > 0) {
      const ring = size * 0.5 + RING_PX * px;
      const start = -Math.PI / 2;
      g.moveTo(c.x + Math.cos(start) * ring, c.y + Math.sin(start) * ring)
        .arc(c.x, c.y, ring, start, start + left * 2 * Math.PI)
        .stroke({ width: RING_PX * px, color: RELOAD_RING });
    }
    const pips = ammoPips(s.asset.ammo, rules.rounds);
    const step = PIP_PX * 2.4 * px;
    const y0 = (y + height) * cs + PIP_PX * 2 * px;
    pips.forEach((full, i) => {
      g.circle(c.x + (i - (pips.length - 1) / 2) * step, y0, PIP_PX * px).fill(full ? AMMO_FULL : AMMO_SPENT);
    });
  }

  /** A line structure in its look, from `a` to `b` (cell centres on its line, m); `caps`:
   * whether each end is the end of the whole line (a trench rounds it off). */
  private drawLine(g: Graphics, look: Exclude<StructureLook, FieldLook | BuildingLook>, a: Vec2, b: Vec2, caps: [boolean, boolean]): void {
    const cs = this.map.cellSize;
    switch (look) {
      case 'sandbags':
        this.strip(g, a, b).fill(SANDBAGS).stroke({ width: 0.3, color: SANDBAGS_EDGE });
        break;
      case 'trench':
        // Dug earth between light rims; a line's ends rounded, so joints read as one trench.
        this.strip(g, a, b).fill(TRENCH).stroke({ width: 0.4, color: TRENCH_RIM });
        if (caps[0]) g.circle(a.x, a.y, cs * 0.5).fill(TRENCH);
        if (caps[1]) g.circle(b.x, b.y, cs * 0.5).fill(TRENCH);
        break;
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

  /** The strip one cell wide from `a` to `b` (m), out past each by half a cell. */
  private strip(g: Graphics, a: Vec2, b: Vec2): Graphics {
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const [ux, uy] = length > 0 ? [(b.x - a.x) / length, (b.y - a.y) / length] : [1, 0];
    const h = this.map.cellSize / 2;
    return g.poly([
      a.x - ux * h - uy * h, a.y - uy * h + ux * h,
      b.x + ux * h - uy * h, b.y + uy * h + ux * h,
      b.x + ux * h + uy * h, b.y + uy * h - ux * h,
      a.x - ux * h + uy * h, a.y - uy * h - ux * h,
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
