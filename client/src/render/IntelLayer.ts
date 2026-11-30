import { Container, Graphics } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, TickEvents } from '../bridge/protocol';
import type { IntelView } from '../bridge/snapshot';
import { arrowPolygon, attackFade, dashes, nearestCellOf, type Point, pulse } from './intel';
import type { Frame, Layer } from './Layer';
import { INTEL, INTEL_ALPHA, INTEL_FLASH_ALPHA, INTEL_RESERVE } from './palette';

/** The arrow's shaft width and head length, and the reserve's thinner arrow's, m. */
const SHAFT = 10;
const HEAD = 26;
const RESERVE_SHAFT = 4;
const RESERVE_HEAD = 14;
/** A gathering's dashes and gaps, m; its slow pulse, ms; the staging ring's radius, m. */
const DASH = 14;
const GAP = 8;
const PULSE_MS = 2400;
const RING = 20;
/** An attack's arrow fades out this long after the attack went in, in ticks (10 s). */
const FADE_TICKS = 200;
/** A new report flashes the arrow for this long, ms. */
const FLASH_MS = 1200;

/** What the arrow points from and to, once worked out for an intel. */
type Course = { key: string; from: Point; to: Point };

/**
 * The enemy commander's plan on the map (plan M8, Step 12), from the snapshot's intel:
 * while it gathers, a broad dashed arrow in the enemy's color from the staging point to the
 * target sector's nearest edge, pulsing slowly, and a ring at the staging point; once the
 * push goes in, the same arrow solid, fading out 10 s later; and a thinner arrow when the
 * reserve follows. A report flashes the arrow. Under the dots, over the territory.
 */
export class IntelLayer implements Layer {
  readonly container = new Container();
  private readonly g = new Graphics();
  private course: Course | undefined;
  /** The tick the attack (or the reserve) was first seen going in. */
  private attackedAt: number | undefined;
  private committedAt: number | undefined;
  private flashAt = -Infinity;

  constructor(
    private readonly map: MapDef,
    private readonly sectors: Grid<number>,
  ) {
    this.container.addChild(this.g);
  }

  /** The steps behind a snapshot: a report flashes the arrow. */
  addEvents(events: readonly TickEvents[]): void {
    if (events.some(({ events: list }) => list.some((e) => e.kind === 'intel'))) this.flashAt = performance.now();
  }

  update({ snapshot }: Frame): void {
    const g = this.g.clear();
    const intel = snapshot?.intel;
    if (!snapshot || !intel || intel.kind === 'quiet') {
      this.attackedAt = undefined;
      this.committedAt = undefined;
      return;
    }
    const course = this.courseOf(intel);
    if (!course) return;
    const now = performance.now();
    const flash = Math.max(0, 1 - (now - this.flashAt) / FLASH_MS) * INTEL_FLASH_ALPHA;
    if (intel.kind === 'massing') {
      this.attackedAt = undefined;
      this.committedAt = undefined;
      const alpha = Math.min(1, INTEL_ALPHA * pulse(now, PULSE_MS, 0.45) + flash);
      for (const [a, b] of dashes(course.from, course.to, DASH, GAP)) {
        if (Math.hypot(course.to.x - b.x, course.to.y - b.y) < HEAD) break;
        g.poly(arrowPolygon(a, b, SHAFT, 0)).fill({ color: INTEL, alpha });
      }
      g.poly(arrowPolygon(this.neck(course), course.to, SHAFT, HEAD)).fill({ color: INTEL, alpha });
      g.circle(course.from.x, course.from.y, RING).stroke({ width: 2, color: INTEL, alpha });
      return;
    }
    this.attackedAt ??= snapshot.tick;
    const fade = attackFade(snapshot.tick - this.attackedAt, FADE_TICKS);
    const alpha = Math.min(1, INTEL_ALPHA * fade + flash);
    if (alpha > 0) g.poly(arrowPolygon(course.from, course.to, SHAFT, HEAD)).fill({ color: INTEL, alpha });
    if (intel.reserve === 'committed') {
      this.committedAt ??= snapshot.tick;
      const r = Math.min(1, attackFade(snapshot.tick - this.committedAt, FADE_TICKS) + flash);
      if (r > 0) g.poly(arrowPolygon(course.from, course.to, RESERVE_SHAFT, RESERVE_HEAD)).fill({ color: INTEL_RESERVE, alpha: r });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  /** Where the head of the arrow starts. */
  private neck(course: Course): Point {
    const length = Math.hypot(course.to.x - course.from.x, course.to.y - course.from.y);
    const t = length === 0 ? 0 : Math.max(0, (length - HEAD) / length);
    return { x: course.from.x + (course.to.x - course.from.x) * t, y: course.from.y + (course.to.y - course.from.y) * t };
  }

  /** The arrow's ends for `intel`, worked out once per staging point and sector. */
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
