// What the editor draws over the map, sized in screen px: sector borders and names, the
// features' outlines and the selection's handles (edit view), the tool's sketch, problems,
// ids and a 50 m grid.
import { Container, Graphics, Text } from 'pixi.js';
import type { Flatten, Problem } from '../../bridge/mapSource';
import { type Doc, type Feature, type FeatureKey, isPathList, isRing, LISTS, type ListName, type Point, sameKey } from '../doc/doc';
import type { Overlay, Vertex, View } from '../doc/store';
import type { Sketch } from '../doc/sketch';
import type { MissionPicture } from '../mission/missionFiles';
import type { ViewsPicture } from '../views';

export type OverlayInput = {
  doc: Doc;
  view: View;
  overlays: readonly Overlay[];
  hidden: readonly ListName[];
  selection: readonly FeatureKey[];
  vertex: Vertex | undefined;
  problems: readonly Problem[];
  sketches: readonly Sketch[];
  flatten: Flatten;
  /** Screen px per meter. */
  zoom: number;
  /** In Missions mode: who holds what, where the player deploys, what's kept and blown. */
  mission?: MissionPicture | undefined;
  /** The Routes and Vehicles overlays. */
  views?: ViewsPicture | undefined;
  /** The map's bounds after a resize being set up: `[x, y, width, height]` (m). */
  bounds?: readonly [number, number, number, number] | undefined;
};

const COLORS: Record<ListName, number> = {
  areas: 0x3f7f3a,
  hills: 0x9b6a2f,
  lines: 0x2f6fb5,
  roads: 0x6b6b6b,
  buildings: 0x8a5a2b,
  bridges: 0x333333,
  sectors: 0xc0392b,
  points: 0x7b2fbf,
  approaches: 0xd35400,
  labels: 0x2c3e50,
};
const SELECTED = 0x1f5fd1;
/** The sides, as in the game (`--def`, `--att`), and the objective's amber. */
const DEFENDER = 0x1f5fd1;
const ATTACKER = 0xc8231d;
const KEEP = 0xe0a000;
const ROUTE = 0x6a1b9a;
const HATCH_PX = 9;
/** The command post's side, m (4 cells of 2 m). */
const COMMAND_POST_M = 8;
const PROBLEM = 0xd0021b;
const WARNING = 0xe08a00;
const GRID = 0x000000;
const GRID_STEP = 50;
const OUTLINE_PX = 1.25;
const SELECTED_PX = 2.5;
const HANDLE_PX = 4.5;
const LABEL_PX = 11;

export class EditOverlay {
  readonly container = new Container();
  private readonly lines = new Graphics();
  private readonly texts = new Container();

  constructor() {
    this.container.addChild(this.lines, this.texts);
  }

  update(input: OverlayInput): void {
    const px = 1 / input.zoom;
    this.lines.clear();
    for (const child of this.texts.removeChildren()) child.destroy();
    const { doc } = input;
    if (input.overlays.includes('grid')) this.grid(doc, px);
    if (input.views) this.views(input.views, px);
    if (input.mission) this.mission(input, input.mission, px);
    if (!input.hidden.includes('sectors')) this.sectors(input, px);
    if (input.view === 'edit') {
      for (const list of LISTS) {
        if (list === 'sectors' || input.hidden.includes(list)) continue;
        for (const f of doc[list] as Feature[]) {
          const selected = input.selection.some((k) => sameKey(k, { list, id: f.id }));
          this.outline(list, f, input.flatten, selected ? SELECTED : COLORS[list], (selected ? SELECTED_PX : OUTLINE_PX) * px);
        }
      }
    }
    for (const key of input.selection) this.handles(input, key, px);
    if (input.overlays.includes('problems')) this.problems(input, px);
    if (input.overlays.includes('ids')) this.ids(input, px);
    for (const s of input.sketches) this.sketch(s, input, px);
    if (input.bounds) {
      const [x, y, w, h] = input.bounds;
      this.lines.rect(x, y, w, h).stroke({ width: 3 * px, color: WARNING });
      this.text(`${w} × ${h} m`, [x + w / 2, y - 10 * px], WARNING, px, LABEL_PX + 1);
    }
  }

  private outline(list: ListName, f: Feature, flatten: Flatten, color: number, width: number): void {
    const g = this.lines;
    if ('at' in f) {
      g.circle(f.at[0], f.at[1], width * 3).stroke({ width, color });
      return;
    }
    if ('rect' in f) {
      g.rect(...f.rect).stroke({ width, color });
      return;
    }
    if (!isPathList(list) || f.points.length < 2) return;
    const closed = isRing(list);
    const line = flatten(f.points, f.smooth ?? false, closed, f.corners ?? []);
    g.poly(line.flat(), closed).stroke({ width, color, join: 'round', cap: 'round' });
    if (list === 'approaches') this.arrowHead(line, color, width);
  }

  private arrowHead(line: readonly Point[], color: number, width: number): void {
    const tip = line.at(-1);
    const before = line.at(-2);
    if (!tip || !before) return;
    const angle = Math.atan2(tip[1] - before[1], tip[0] - before[0]);
    const size = width * 8;
    const wing = (side: number): Point => [tip[0] - size * Math.cos(angle + side * 0.5), tip[1] - size * Math.sin(angle + side * 0.5)];
    this.lines.poly([...wing(1), ...tip, ...wing(-1)], false).stroke({ width, color, join: 'round' });
  }

  private sectors(input: OverlayInput, px: number): void {
    for (const s of input.doc.sectors) {
      if (s.points.length < 3) continue;
      const ring = input.flatten(s.points, s.smooth ?? false, true, s.corners ?? []);
      this.lines.poly(ring.flat(), true).stroke({ width: 1.5 * px, color: COLORS.sectors, alpha: 0.8 });
      const n = ring.length;
      const middle: Point = [ring.reduce((a, p) => a + p[0], 0) / n, ring.reduce((a, p) => a + p[1], 0) / n];
      this.text(s.name, middle, COLORS.sectors, px, LABEL_PX + 1);
    }
  }

  /** Cells vehicles can't enter, washed red; the walk from each entry to each rally point,
   * with its length. */
  private views(v: ViewsPicture, px: number): void {
    const g = this.lines;
    if (v.blocked) {
      const { runs, cell } = v.blocked;
      for (let i = 0; i + 2 < runs.length; i += 3) g.rect((runs[i] ?? 0) * cell, (runs[i + 1] ?? 0) * cell, (runs[i + 2] ?? 0) * cell, cell);
      g.fill({ color: PROBLEM, alpha: 0.22 });
    }
    for (const r of v.routes ?? []) {
      if (r.points.length < 2) continue;
      g.poly(r.points.flat(), false).stroke({ width: 1.5 * px, color: ROUTE, alpha: 0.85, join: 'round' });
      const end = r.points.at(-1);
      if (end) this.text(`${r.entry} → ${r.sector} ${r.meters} m`, end, ROUTE, px, LABEL_PX - 1);
    }
  }

  /** Sectors washed in their holder's color, the deployment area hatched, the kept sectors
   * outlined in amber, bridges to blow crossed out, each side's home, and the command post on its ground. */
  private mission(input: OverlayInput, m: MissionPicture, px: number): void {
    const g = this.lines;
    for (const s of input.doc.sectors) {
      if (s.points.length < 3) continue;
      const ring = input.flatten(s.points, s.smooth ?? false, true, s.corners ?? []);
      const side = m.defender.includes(s.name) ? DEFENDER : m.attacker.includes(s.name) ? ATTACKER : undefined;
      if (side !== undefined) g.poly(ring.flat(), true).fill({ color: side, alpha: 0.18 });
      if (m.deploy.includes(s.name)) this.hatch(ring, DEFENDER, px);
      if (m.keep.includes(s.name)) g.poly(ring.flat(), true).stroke({ width: 4 * px, color: KEEP, alpha: 0.9 });
    }
    for (const b of m.bridges) {
      const [x, y, w, h] = b.rect;
      g.rect(x, y, w, h).stroke({ width: (b.target ? 3 : 1.5) * px, color: b.target ? ATTACKER : 0x333333 });
      if (b.target) {
        g.moveTo(x, y).lineTo(x + w, y + h).moveTo(x + w, y).lineTo(x, y + h).stroke({ width: 2 * px, color: ATTACKER });
        this.text(`blow ${b.name}`, [x + w / 2, y - 8 * px], ATTACKER, px, LABEL_PX);
      }
    }
    for (const [side, at, color] of [
      ['defender home', m.homes.defender, DEFENDER],
      ['attacker home', m.homes.attacker, ATTACKER],
    ] as const) {
      g.circle(at[0], at[1], 7 * px).fill({ color, alpha: 0.9 }).stroke({ width: 2 * px, color: 0xffffff });
      this.text(side, [at[0], at[1] + 14 * px], color, px, LABEL_PX - 1);
    }
    if (m.commandPost) {
      const [x, y] = m.commandPost;
      const half = COMMAND_POST_M / 2;
      g.rect(x - half, y - half, COMMAND_POST_M, COMMAND_POST_M).fill({ color: DEFENDER, alpha: 0.5 }).stroke({ width: 2 * px, color: DEFENDER });
      this.text('command post', [x, y + half + 10 * px], DEFENDER, px, LABEL_PX - 1);
    }
  }

  /** Diagonal lines across a ring's box, kept to the ring by a stencil-free test of each
   * line's middle sample points. */
  private hatch(ring: readonly Point[], color: number, px: number): void {
    const xs = ring.map((p) => p[0]);
    const ys = ring.map((p) => p[1]);
    const [x0, y0, x1, y1] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
    const step = HATCH_PX * px;
    const g = this.lines;
    // Short dashes along each diagonal, drawn where they lie inside the ring.
    for (let c = x0 - (y1 - y0); c < x1; c += step) {
      for (let t = 0; t < y1 - y0; t += step / 2) {
        const a: Point = [c + t, y0 + t];
        const b: Point = [c + t + step / 4, y0 + t + step / 4];
        if (inside(ring, a) && inside(ring, b)) g.moveTo(...a).lineTo(...b);
      }
    }
    g.stroke({ width: px, color, alpha: 0.6 });
  }

  private handles(input: OverlayInput, key: FeatureKey, px: number): void {
    const f = (input.doc[key.list] as Feature[]).find((x) => x.id === key.id);
    if (!f) return;
    const g = this.lines;
    if (key.list === 'sectors' && 'points' in f) this.outline('sectors', f, input.flatten, SELECTED, SELECTED_PX * px);
    const points: Point[] = 'points' in f ? f.points : 'rect' in f ? corners(f.rect) : [f.at];
    const sharp = 'corners' in f ? (f.corners ?? []) : [];
    points.forEach((p, i) => {
      const picked = input.vertex && sameKey(input.vertex.key, key) && input.vertex.index === i;
      const h = HANDLE_PX * px;
      const fill = picked ? SELECTED : 0xffffff;
      if (sharp.includes(i)) g.poly([p[0], p[1] - h, p[0] + h, p[1], p[0], p[1] + h, p[0] - h, p[1]], true);
      else g.rect(p[0] - h, p[1] - h, 2 * h, 2 * h);
      g.fill(fill).stroke({ width: 1.5 * px, color: SELECTED });
    });
  }

  private problems(input: OverlayInput, px: number): void {
    for (const p of input.problems) {
      const color = p.severity === 'error' ? PROBLEM : WARNING;
      for (const ref of p.features) {
        for (const list of LISTS) {
          const f = (input.doc[list] as Feature[]).find((x) => x.id === ref.id);
          if (f) this.outline(list, f, input.flatten, color, 2.5 * px);
        }
      }
      if (p.at) this.lines.circle(p.at[0], p.at[1], 10 * px).stroke({ width: 2.5 * px, color });
    }
  }

  private ids(input: OverlayInput, px: number): void {
    for (const list of LISTS) {
      if (input.hidden.includes(list)) continue;
      for (const f of input.doc[list] as Feature[]) {
        const at: Point | undefined = 'at' in f ? f.at : 'rect' in f ? [f.rect[0] + f.rect[2] / 2, f.rect[1] + f.rect[3] / 2] : f.points[0];
        if (at) this.text(f.id, at, COLORS[list], px, LABEL_PX - 1);
      }
    }
  }

  private grid(doc: Doc, px: number): void {
    const { width, height } = doc.size;
    for (let x = 0; x <= width; x += GRID_STEP) {
      this.lines.moveTo(x, 0).lineTo(x, height);
      this.text(String(x), [x, 0], GRID, px, LABEL_PX - 2, [0.5, 0]);
    }
    for (let y = 0; y <= height; y += GRID_STEP) {
      this.lines.moveTo(0, y).lineTo(width, y);
      if (y > 0) this.text(String(y), [0, y], GRID, px, LABEL_PX - 2, [0, 0.5]);
    }
    this.lines.stroke({ width: px, color: GRID, alpha: 0.25 });
  }

  private sketch(s: Sketch, input: OverlayInput, px: number): void {
    const g = this.lines;
    switch (s.kind) {
      case 'snap':
        g.circle(s.at[0], s.at[1], 5 * px).stroke({ width: 1.5 * px, color: SELECTED });
        break;
      case 'path': {
        if (s.points.length >= 2) {
          const line = input.flatten(s.points, s.smooth, s.closed && s.points.length >= 3, s.corners);
          if (s.width > 0) g.poly(line.flat(), false).stroke({ width: s.width, color: SELECTED, alpha: 0.25, cap: 'round', join: 'round' });
          g.poly(line.flat(), s.closed && s.points.length >= 3).stroke({ width: 2 * px, color: SELECTED, join: 'round' });
        }
        for (const p of s.points) g.circle(p[0], p[1], 3.5 * px).fill(0xffffff).stroke({ width: 1.5 * px, color: SELECTED });
        break;
      }
      case 'rect':
        g.rect(...s.rect)
          .fill({ color: s.hint === 'ok' ? SELECTED : PROBLEM, alpha: 0.2 })
          .stroke({ width: 2 * px, color: s.hint === 'ok' ? SELECTED : PROBLEM });
        this.text(`${s.rect[2]} × ${s.rect[3]} m`, [s.rect[0] + s.rect[2] / 2, s.rect[1] - 8 * px], SELECTED, px, LABEL_PX);
        break;
      case 'cut':
        g.poly(s.points.flat(), false).stroke({ width: 2 * px, color: PROBLEM });
        break;
      case 'sight': {
        const c = s.cell;
        for (let i = 0; i + 1 < s.cells.length; i += 2) g.rect((s.cells[i] ?? 0) * c, (s.cells[i + 1] ?? 0) * c, c, c);
        g.fill({ color: 0xfff3a0, alpha: 0.45 });
        g.circle(s.eye[0], s.eye[1], s.range).stroke({ width: px, color: SELECTED, alpha: 0.6 });
        g.circle(s.eye[0], s.eye[1], 4 * px).fill(SELECTED);
        this.text(`${s.range} m`, [s.eye[0], s.eye[1] - s.range], SELECTED, px, LABEL_PX);
        break;
      }
      case 'marquee': {
        const [a, b] = [s.from, s.to];
        g.rect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]))
          .fill({ color: SELECTED, alpha: 0.08 })
          .stroke({ width: 1.5 * px, color: SELECTED, alpha: s.touch ? 0.6 : 1 });
        break;
      }
      case 'frame': {
        const h = HANDLE_PX * px;
        g.poly(s.corners.flat(), true).stroke({ width: 1.5 * px, color: SELECTED, alpha: 0.8 });
        for (const p of s.corners) g.rect(p[0] - h, p[1] - h, 2 * h, 2 * h).fill(0xffffff).stroke({ width: 1.5 * px, color: SELECTED });
        g.circle(s.turn[0], s.turn[1], h).fill(0xffffff).stroke({ width: 1.5 * px, color: SELECTED });
        break;
      }
      case 'template':
        g.poly(s.corners.flat(), true).stroke({ width: 2 * px, color: SELECTED });
        if (s.handles) {
          const h = HANDLE_PX * px;
          for (const p of s.corners) g.rect(p[0] - h, p[1] - h, 2 * h, 2 * h).fill(0xffffff).stroke({ width: 1.5 * px, color: SELECTED });
        }
        break;
      case 'measure': {
        const [a, b] = [s.from, s.to];
        for (const r of s.rings) {
          g.circle(a[0], a[1], r.range).stroke({ width: px, color: SELECTED, alpha: 0.5 });
          this.text(`${r.name} ${r.range} m`, [a[0], a[1] - r.range], SELECTED, px, LABEL_PX - 1);
        }
        g.moveTo(...a)
          .lineTo(...b)
          .stroke({ width: 2 * px, color: SELECTED });
        const d = Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) * 10) / 10;
        this.text(`${d} m`, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], SELECTED, px, LABEL_PX + 1);
        break;
      }
    }
  }

  private text(text: string, at: Point, color: number, px: number, size: number, anchor: [number, number] = [0.5, 0.5]): void {
    const t = new Text({ text, style: { fontFamily: 'Barlow, sans-serif', fontSize: size * 2, fill: color, stroke: { color: 0xffffff, width: 4 } } });
    t.anchor.set(...anchor);
    t.scale.set(px / 2);
    t.position.set(at[0], at[1]);
    this.texts.addChild(t);
  }
}

/** Even-odd: whether `p` lies inside the ring. */
function inside(ring: readonly Point[], p: Point): boolean {
  let yes = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const a = ring[i];
    const b = ring[j];
    if (!a || !b) continue;
    if (a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) yes = !yes;
  }
  return yes;
}

function corners([x, y, w, h]: readonly number[]): Point[] {
  return [
    [x ?? 0, y ?? 0],
    [(x ?? 0) + (w ?? 0), y ?? 0],
    [(x ?? 0) + (w ?? 0), (y ?? 0) + (h ?? 0)],
    [x ?? 0, (y ?? 0) + (h ?? 0)],
  ];
}
