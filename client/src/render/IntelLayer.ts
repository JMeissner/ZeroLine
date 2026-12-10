import { Container, Graphics, Text } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, TickEvents } from '../bridge/protocol';
import type { IntelView, MarkView, Snapshot } from '../bridge/snapshot';
import {
  arrowPolygon,
  attackFade,
  type Conveyor,
  type Crossing,
  conveyor,
  dashes,
  edgePointer,
  heading,
  nearestCellOf,
  type Point,
  pop,
  ringArcs,
  vee,
  veeCrossings,
} from './intel';
import type { Frame, Layer } from './Layer';
import { INTEL, INTEL_ARROW_HEAD_PX, INTEL_ARROW_PX, INTEL_LINE_PX, INTEL_RESERVE, INTEL_RING_PX, LABEL_HALO } from './palette';

/** Sizes in screen px, constant at every zoom: a massing chevron's line as it enters (it
 * thins as it shrinks, to no less than the minimum), the gap the ring leaves round a
 * chevron crossing it, the reserve's thinner arrow (shaft and head), the label, and the pointer at the
 * view's edge. */
const CHEVRON_LINE_PX = 2.2;
const CHEVRON_LINE_MIN_PX = 0.75;
const KNOCKOUT_PX = 1.5;
const RESERVE_ARROW_PX = 5;
const RESERVE_HEAD_PX = 16;
const LABEL_PX = 11;
const LABEL_GAP_PX = 6;
const POINTER_PX = 16;
const POINTER_MARGIN_PX = 18;
/** A massing chevron's width across, in ring radii, as it enters. */
const CHEVRON_WIDTH = 0.8;
/** How the massing chevrons run in toward the center (distances in ring radii). */
const BELT: Conveyor = { period: 2000, count: 2, from: 1.45, to: 0.2, shrink: 0.35, fadeIn: 0.15, fadeOut: 0.35 };
/** Where the chevrons come from: outward from the ring's center, one per side. */
const SIDES: readonly Point[] = [
  { x: 0, y: -1 },
  { x: 1, y: 0 },
  { x: 0, y: 1 },
  { x: -1, y: 0 },
];
/** An attack's arrow fades out this long after the attack went in, in ticks (10 s). */
const FADE_TICKS = 200;
/** A new report pops the mark and label: from this scale, over this long (ms). */
const POP_FROM = 1.2;
const POP_MS = 600;

/** The other marks: a fixing group's dashes and gaps (screen px), and how strongly they draw. */
const DASH_PX = 10;
const GAP_PX = 7;
const OTHER_ALPHA = 0.75;
/** Their labels, by kind. */
const MARK_LABELS: Record<MarkView['kind'], string> = {
  massing: 'Massing',
  attacking: 'Attacking',
  fixing: 'Fixing',
  bypassing: 'Bypassing',
  sieging: 'Siege',
};

/** What the push runs from and to, once worked out for an intel. */
type Course = { key: string; from: Point; to: Point };

/**
 * The enemy commander's plan on the map (plan M8, Step 12; redrawn in M11.3c and after),
 * from the snapshot's intel, in screen px like the map's other marks. While it gathers: a
 * ring at the staging point in the enemy's color, with open chevrons on each side running
 * in toward its center, shrinking and fading as the next start outside, the ring leaving a
 * gap where one crosses it; labelled "Massing" (or "Armor massing"). It doesn't show where
 * they'll push. A chevron at the view's edge points at a staging point off screen. Once the
 * push goes in: no ring, a block arrow from where its edge was to the target sector's
 * nearest edge, fading out 10 s later, and a thinner one when the reserve follows. A new
 * report pops the mark and label. Under the dots, over the territory.
 *
 * Every other mark of the plan (plan M17: another axis, an anvil, a decoy, a thrust, a
 * siege) is drawn plain, without the animation: a ring for a massing or a siege, a block
 * arrow for an attack or vehicles bypassing toward their sector, dashes from a firing line
 * to the sector it fixes; each labelled.
 */
export class IntelLayer implements Layer {
  readonly container = new Container();
  private readonly g = new Graphics();
  private readonly label: Text;
  private course: Course | undefined;
  /** The tick the attack (or the reserve) was first seen going in. */
  private attackedAt: number | undefined;
  private committedAt: number | undefined;
  private reportAt = -Infinity;
  /** The other marks' labels, as many as were needed so far. */
  private readonly labels: Text[] = [];
  /** Each other mark's target cell, by sector and point. */
  private readonly ends = new Map<string, Point | undefined>();

  constructor(
    private readonly map: MapDef,
    private readonly sectors: Grid<number>,
  ) {
    this.label = markLabel();
    this.label.visible = false;
    this.container.addChild(this.g, this.label);
  }

  /** The steps behind a snapshot: a report pops the mark. */
  addEvents(events: readonly TickEvents[]): void {
    if (events.some(({ events: list }) => list.some((e) => e.kind === 'intel'))) this.reportAt = performance.now();
  }

  update({ snapshot, camera, view }: Frame): void {
    const g = this.g.clear();
    this.label.visible = false;
    for (const l of this.labels) l.visible = false;
    if (snapshot) this.others(g, snapshot, 1 / camera.zoom);
    const intel = snapshot?.intel;
    if (!snapshot || !intel || intel.kind === 'quiet') {
      this.attackedAt = undefined;
      this.committedAt = undefined;
      return;
    }
    const course = this.courseOf(intel);
    if (!course) return;
    const px = 1 / camera.zoom;
    const now = performance.now();
    if (intel.kind === 'massing') {
      this.attackedAt = undefined;
      this.committedAt = undefined;
      this.massing(g, course, intel.armor, px, now);
      const pointer = edgePointer(course.from, view, POINTER_MARGIN_PX * px);
      if (pointer) strokeVee(g, vee(pointer.at, pointer.along, POINTER_PX * px), { width: INTEL_LINE_PX * px, color: INTEL, alpha: 1 });
      return;
    }
    this.attackedAt ??= snapshot.tick;
    const fade = attackFade(snapshot.tick - this.attackedAt, FADE_TICKS);
    if (fade > 0) pushArrow(g, course.from, course.to, px, { color: INTEL, alpha: fade });
    if (intel.reserve === 'committed') {
      this.committedAt ??= snapshot.tick;
      const r = attackFade(snapshot.tick - this.committedAt, FADE_TICKS);
      if (r > 0) pushArrow(g, course.from, course.to, px, { color: INTEL_RESERVE, alpha: r, width: RESERVE_ARROW_PX, head: RESERVE_HEAD_PX });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  /** The ring, its chevrons running in, and its label. */
  private massing(g: Graphics, course: Course, armor: boolean, px: number, now: number): void {
    const { from, to } = course;
    const scale = pop(now - this.reportAt, POP_MS, POP_FROM);
    const radius = INTEL_RING_PX * px * scale;
    const chevrons: { line: number[]; width: number; alpha: number }[] = [];
    const crossings: Crossing[] = [];
    for (const belt of conveyor(now, BELT)) {
      if (belt.alpha <= 0) continue;
      const width = Math.max(CHEVRON_LINE_PX * scale * belt.scale, CHEVRON_LINE_MIN_PX) * px;
      const across = CHEVRON_WIDTH * radius * belt.scale;
      for (const side of SIDES) {
        const tip = { x: from.x + side.x * belt.distance * radius, y: from.y + side.y * belt.distance * radius };
        const along = { x: -side.x, y: -side.y };
        chevrons.push({ line: vee(tip, along, across), width, alpha: belt.alpha });
        crossings.push(...veeCrossings(tip, along, across, width, KNOCKOUT_PX * px));
      }
    }
    const line = INTEL_LINE_PX * px * scale;
    for (const [a, b] of ringArcs(from, radius, line, crossings)) {
      g.moveTo(from.x + Math.cos(a) * radius, from.y + Math.sin(a) * radius).arc(from.x, from.y, radius, a, b);
    }
    g.stroke({ width: line, color: INTEL });
    for (const c of chevrons) strokeVee(g, c.line, { width: c.width, color: INTEL, alpha: c.alpha });

    // Beside the mark, clear of its outermost chevrons, on the side away from the target.
    const label = this.label;
    label.visible = true;
    label.text = armor ? 'Armor massing' : 'Massing';
    const left = to.x > from.x;
    const reach = radius * (BELT.from + CHEVRON_WIDTH * 0.5) + LABEL_GAP_PX * px;
    label.anchor.set(left ? 1 : 0, 0.5);
    label.position.set(from.x + (left ? -1 : 1) * reach, from.y);
    label.scale.set(px * scale);
  }

  /** The marks but the main one (the snapshot's intel), plain. */
  private others(g: Graphics, snapshot: Snapshot, px: number): void {
    const main = snapshot.intel;
    const isMain = (m: MarkView) =>
      (main.kind === 'massing' && m.kind === 'massing' && m.sector === main.sector && m.at.x === main.at.x && m.at.y === main.at.y) ||
      (main.kind === 'attacking' && m.kind === 'attacking' && m.sector === main.sector && m.at.x === main.from.x && m.at.y === main.from.y);
    let used = 0;
    for (const m of snapshot.marks) {
      if (isMain(m)) continue;
      const to = this.endOf(m);
      if (!to) continue;
      const style = { color: INTEL, alpha: OTHER_ALPHA };
      const radius = INTEL_RING_PX * px;
      switch (m.kind) {
        case 'massing':
        case 'sieging':
          g.circle(m.at.x, m.at.y, radius).stroke({ width: INTEL_LINE_PX * px, ...style });
          if (m.kind === 'sieging') {
            for (const [a, b] of dashes(m.at, to, DASH_PX * px, GAP_PX * px)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
            g.stroke({ width: INTEL_LINE_PX * px, ...style });
          }
          break;
        case 'attacking':
        case 'bypassing':
          pushArrow(g, m.at, to, px, m.kind === 'bypassing' ? style : { ...style, alpha: OTHER_ALPHA * 0.7 });
          break;
        case 'fixing':
          for (const [a, b] of dashes(m.at, to, DASH_PX * px, GAP_PX * px)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
          g.stroke({ width: INTEL_LINE_PX * px, ...style });
          break;
      }
      let label = this.labels[used];
      if (!label) {
        label = markLabel();
        this.labels.push(label);
        this.container.addChild(label);
      }
      used++;
      label.visible = true;
      label.text = m.armor && m.kind === 'massing' ? 'Armor massing' : MARK_LABELS[m.kind];
      const left = to.x > m.at.x;
      label.anchor.set(left ? 1 : 0, 0.5);
      label.position.set(m.at.x + (left ? -1 : 1) * (radius + LABEL_GAP_PX * px), m.at.y);
      label.scale.set(px);
      label.alpha = OTHER_ALPHA;
    }
  }

  /** The target cell nearest a mark's point, worked out once per sector and point. */
  private endOf(m: MarkView): Point | undefined {
    const key = `${m.sector}@${m.at.x},${m.at.y}`;
    if (!this.ends.has(key)) this.ends.set(key, nearestCellOf(this.sectors, m.sector, m.at, this.map.cellSize));
    return this.ends.get(key);
  }

  /** The push's ends for `intel`, worked out once per staging point and sector. */
  private courseOf(intel: Exclude<IntelView, { kind: 'quiet' }>): Course | undefined {
    const from = intel.kind === 'massing' ? intel.at : intel.from;
    const key = `${intel.sector}@${from.x},${from.y}`;
    if (this.course?.key !== key) {
      const to = nearestCellOf(this.sectors, intel.sector, from, this.map.cellSize);
      this.course = to && { key, from, to };
    }
    return this.course;
  }
}

/** A mark's label: small, bold, in the enemy's color with a halo. */
function markLabel(): Text {
  return new Text({
    text: '',
    anchor: { x: 0, y: 0.5 },
    style: {
      fontFamily: 'system-ui, sans-serif',
      fontSize: LABEL_PX,
      fontWeight: '600',
      fill: INTEL,
      stroke: { color: LABEL_HALO, width: 3, alpha: 0.85, join: 'round' },
    },
  });
}

/** Strokes a `vee` polyline with sharp corners. */
function strokeVee(g: Graphics, line: readonly number[], style: { width: number; color: number; alpha: number }): void {
  const [lx = 0, ly = 0, tx = 0, ty = 0, rx = 0, ry = 0] = line;
  g.moveTo(lx, ly).lineTo(tx, ty).lineTo(rx, ry).stroke({ ...style, join: 'miter', cap: 'butt' });
}

/**
 * A push from `from` to `to` (an attack going in, and the debrief's pushes): a block arrow
 * like the approaches in prep, from where the massing ring's edge was (no ring) to `to`,
 * `width` screen px wide with a `head` px head (`INTEL_ARROW_PX` and `INTEL_ARROW_HEAD_PX`
 * unless given). `px` is m per screen px (`1 / zoom`).
 */
export function pushArrow(
  g: Graphics,
  from: Point,
  to: Point,
  px: number,
  { color, alpha, width = INTEL_ARROW_PX, head = INTEL_ARROW_HEAD_PX }: { color: number; alpha: number; width?: number; head?: number },
): void {
  const radius = INTEL_RING_PX * px;
  if (Math.hypot(to.x - from.x, to.y - from.y) <= radius) return;
  const along = heading(from, to);
  const start = { x: from.x + along.x * radius, y: from.y + along.y * radius };
  g.poly(arrowPolygon(start, to, width * px, head * px)).fill({ color, alpha });
}
