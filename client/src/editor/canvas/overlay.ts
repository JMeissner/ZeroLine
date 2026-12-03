// What the editor draws over the map, sized in screen px: sector borders and names, the
// features' outlines and the selection's handles (edit view), the tool's sketch, problems,
// ids and a 50 m grid.
import { Container, Graphics, Text } from 'pixi.js';
import type { Flatten, Problem } from '../../bridge/mapSource';
import { type Doc, type Feature, type FeatureKey, isPathList, isRing, LISTS, type ListName, type Point, sameKey } from '../doc/doc';
import type { Overlay, Vertex, View } from '../doc/store';
import type { Sketch } from '../doc/sketch';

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

function corners([x, y, w, h]: readonly number[]): Point[] {
  return [
    [x ?? 0, y ?? 0],
    [(x ?? 0) + (w ?? 0), y ?? 0],
    [(x ?? 0) + (w ?? 0), (y ?? 0) + (h ?? 0)],
    [x ?? 0, (y ?? 0) + (h ?? 0)],
  ];
}
