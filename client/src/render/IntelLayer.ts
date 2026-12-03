import { Container, Graphics, Text } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, TickEvents } from '../bridge/protocol';
import type { IntelView } from '../bridge/snapshot';
import { attackFade, chevron, dashes, edgePointer, ellipseDashes, flow, heading, nearestCellOf, type Point, pop } from './intel';
import type { Frame, Layer } from './Layer';
import { INTEL, INTEL_HEAD_PX, INTEL_LINE_PX, INTEL_RESERVE, LABEL_HALO } from './palette';

/** Sizes in screen px, constant at every zoom: the assembly area's outline (across and
 * along the arrow), the attack's thicker line, the dashes and how fast they flow toward
 * the target (px/s), the label, and the pointer at the view's edge. */
const AREA_ACROSS_PX = 18;
const AREA_DEEP_PX = 12;
const AREA_DASHES = 12;
const ATTACK_LINE_PX = 3;
const DASH_PX = 8;
const GAP_PX = 6;
const FLOW_PX = 10;
const LABEL_PX = 11;
const LABEL_GAP_PX = 6;
const POINTER_PX = 14;
const POINTER_MARGIN_PX = 18;
/** An attack's line fades out this long after the attack went in, in ticks (10 s). */
const FADE_TICKS = 200;
/** A new report pops the outline and label: from this scale, over this long (ms). */
const POP_FROM = 1.2;
const POP_MS = 600;

/** What the line runs from and to, once worked out for an intel. */
type Course = { key: string; from: Point; to: Point };

/**
 * The enemy commander's plan on the map (plan M8, Step 12; redrawn in M11.3c), from the
 * snapshot's intel, in screen px like the map's other marks. While it gathers: an
 * assembly-area outline (a dashed ellipse) at the staging point in the enemy's color,
 * labelled "Massing" (or "Armor massing"), and a thin dashed line from it to the target
 * sector's nearest edge with an open chevron, its dashes flowing slowly toward the target;
 * a small chevron at the view's edge points at a staging point off screen. Once the push
 * goes in: the same line solid and thicker with a filled chevron, fading out 10 s later,
 * and a thinner one when the reserve follows. A new report pops the outline and label.
 * Under the dots, over the territory.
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

  constructor(
    private readonly map: MapDef,
    private readonly sectors: Grid<number>,
  ) {
    this.label = new Text({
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
      if (pointer) g.poly(chevron(pointer.at, pointer.along, POINTER_PX * px)).fill(INTEL);
      return;
    }
    this.attackedAt ??= snapshot.tick;
    const fade = attackFade(snapshot.tick - this.attackedAt, FADE_TICKS);
    if (fade > 0) solidArrow(g, course.from, course.to, { width: ATTACK_LINE_PX * px, head: INTEL_HEAD_PX * px, color: INTEL, alpha: fade });
    if (intel.reserve === 'committed') {
      this.committedAt ??= snapshot.tick;
      const r = attackFade(snapshot.tick - this.committedAt, FADE_TICKS);
      if (r > 0) solidArrow(g, course.from, course.to, { width: INTEL_LINE_PX * px, head: INTEL_HEAD_PX * 0.8 * px, color: INTEL_RESERVE, alpha: r });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  /** The assembly area, its label and its flowing dashed line. */
  private massing(g: Graphics, course: Course, armor: boolean, px: number, now: number): void {
    const { from, to } = course;
    const along = heading(from, to);
    const scale = pop(now - this.reportAt, POP_MS, POP_FROM);
    const across = AREA_ACROSS_PX * px * scale;
    const deep = AREA_DEEP_PX * px * scale;
    for (const dash of ellipseDashes(from, along, across, deep, AREA_DASHES)) {
      g.poly(dash.flatMap((p) => [p.x, p.y]), false);
    }
    g.stroke({ width: INTEL_LINE_PX * px, color: INTEL });

    const start = { x: from.x + along.x * deep, y: from.y + along.y * deep };
    const head = INTEL_HEAD_PX * px;
    const offset = flow(now, FLOW_PX * px, (DASH_PX + GAP_PX) * px);
    for (const [a, b] of dashes(start, to, DASH_PX * px, GAP_PX * px, offset)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
    const [lx = 0, ly = 0, tx = 0, ty = 0, rx = 0, ry = 0] = chevron(to, along, head);
    g.moveTo(lx, ly).lineTo(tx, ty).lineTo(rx, ry);
    g.stroke({ width: INTEL_LINE_PX * px, color: INTEL, cap: 'round', join: 'round' });

    // Beside the outline, on the side away from the target.
    const label = this.label;
    label.visible = true;
    label.text = armor ? 'Armor massing' : 'Massing';
    const left = to.x > from.x;
    label.anchor.set(left ? 1 : 0, 0.5);
    label.position.set(from.x + (left ? -1 : 1) * (across + LABEL_GAP_PX * px), from.y);
    label.scale.set(px * scale);
  }

  /** The line's ends for `intel`, worked out once per staging point and sector. */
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

/** A thin solid line from `from` to a filled chevron at `to` (an attack going in, and the
 * debrief's pushes). Sizes in m: multiply screen px by `1 / zoom`. */
export function solidArrow(
  g: Graphics,
  from: Point,
  to: Point,
  { width, head, color, alpha }: { width: number; head: number; color: number; alpha: number },
): void {
  const along = heading(from, to);
  const neck = { x: to.x - along.x * head * 0.55, y: to.y - along.y * head * 0.55 };
  g.moveTo(from.x, from.y).lineTo(neck.x, neck.y).stroke({ width, color, alpha, cap: 'round' });
  g.poly(chevron(to, along, head)).fill({ color, alpha });
}
