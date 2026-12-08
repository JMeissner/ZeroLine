import { Container, Graphics } from 'pixi.js';
import type { Catalog, TickEvents } from '../bridge/protocol';
import { BLAST_MS, channelRun, Effects, IMPACT_MS, LOB_APEX_M, lobFall, MARK_MS, tracerSegment } from './effects';
import type { Frame, Layer } from './Layer';
import {
  AIRCRAFT_SHADOW,
  AIRCRAFT_SHADOW_ALPHA,
  BLAST,
  BULLET_FLASH,
  DEATH_MARK,
  HIT_FLASH,
  MISS_PUFF,
  SHELL,
  SHELL_PX,
  TRACER,
} from './palette';
import { leavesWreck } from './wrecks';

/** Tracer lengths by look, m. */
const TRACER_M = { bullet: 6, shell: 5, rocket: 3, lob: 0 } as const;
/** Line widths in screen px, constant at every zoom. */
const TRACER_PX = 1.5;
const ROCKET_PX = 2.5;
const BLAST_PX = 2;
/** Sizes in meters. */
const FLASH_M = 0.9;
const PUFF_M = 0.7;
const MARK_M = 0.7;
/** How wide a blast running along a trench is drawn, m. */
const CHANNEL_M = 1.6;
/** How often the (slowly fading) death marks are redrawn, ms. */
const MARK_REDRAW_MS = 500;

/** Shots, blasts and deaths: tracers flying to their targets, a mortar's shells on their
 * arcs, flashes, puffs, rings, blasts running along trenches, marks (a vehicle leaves a wreck
 * instead: WreckLayer). */
export class EffectLayer implements Layer {
  readonly container = new Container();
  private readonly marks = new Graphics();
  private readonly live = new Graphics();
  private readonly effects: Effects;
  private marksDrawnAt = -Infinity;
  private marksCount = 0;

  constructor(catalog: Catalog) {
    this.effects = new Effects(
      catalog.weapons.map((w) => w.look),
      Math.random,
      (unit) => leavesWreck(catalog.units, unit),
      catalog.weapons.map((w) => (w.trajectory.kind === 'arc' ? w.trajectory.flight * 1000 : undefined)),
    );
    this.container.addChild(this.marks, this.live);
  }

  add(events: readonly TickEvents[], tick: number, tickMs: number): void {
    this.effects.add(events, tick, tickMs, performance.now());
  }

  update({ camera }: Frame): void {
    const now = performance.now();
    const px = 1 / camera.zoom;
    this.effects.expire(now);
    if (now - this.marksDrawnAt > MARK_REDRAW_MS || this.effects.marks.length !== this.marksCount) {
      this.drawMarks(now);
    }

    const g = this.live.clear();
    for (const t of this.effects.tracers) {
      if (t.look === 'lob') {
        // A mortar's shell: its shadow runs along the ground, the shell rises and falls over
        // it, bigger the higher it is. Where it lands, the sim's explosion takes over.
        const fall = lobFall(t, now);
        if (!fall) continue;
        g.circle(fall.shadow.x, fall.shadow.y, (SHELL_PX.shadow / 2) * px).fill({ color: AIRCRAFT_SHADOW, alpha: AIRCRAFT_SHADOW_ALPHA });
        const size = 1 + (0.6 * fall.lift) / LOB_APEX_M;
        g.circle(fall.body.x, fall.body.y, (SHELL_PX.width / 2) * size * px).fill({ color: SHELL });
        continue;
      }
      const segment = tracerSegment(t, now, TRACER_M[t.look]);
      if (segment) {
        const width = (t.look === 'rocket' ? ROCKET_PX : TRACER_PX) * px;
        if (t.look === 'rocket') {
          g.moveTo(t.from.x, t.from.y).lineTo(segment.head.x, segment.head.y);
          g.stroke({ width: width * 0.6, color: MISS_PUFF, alpha: 0.35 });
        }
        g.moveTo(segment.tail.x, segment.tail.y).lineTo(segment.head.x, segment.head.y);
        g.stroke({ width, color: TRACER, alpha: 0.9 });
        continue;
      }
      const since = now - t.startMs - t.flightMs;
      if (since < 0 || since > IMPACT_MS) continue;
      const fade = 1 - since / IMPACT_MS;
      const bullet = t.look === 'bullet';
      const big = bullet ? 1 : 2.5;
      const flash = bullet ? BULLET_FLASH : HIT_FLASH;
      if (t.hit) g.circle(t.impact.x, t.impact.y, FLASH_M * big).fill({ color: flash, alpha: fade });
      else g.circle(t.impact.x, t.impact.y, PUFF_M * big).fill({ color: MISS_PUFF, alpha: 0.6 * fade });
    }
    for (const b of this.effects.blasts) {
      const t = Math.min(1, Math.max(0, (now - b.startMs) / BLAST_MS));
      g.circle(b.at.x, b.at.y, b.radius * (0.3 + 0.7 * t)).stroke({ width: BLAST_PX * px, color: BLAST, alpha: 1 - t });
      g.circle(b.at.x, b.at.y, b.radius * 0.5 * t).fill({ color: BLAST, alpha: 0.25 * (1 - t) });
    }
    // A blast running along a trench: a flash down the trench, its head bright.
    for (const c of this.effects.channels) {
      const { head, fade } = channelRun(c, now);
      g.moveTo(c.from.x, c.from.y).lineTo(head.x, head.y).stroke({ width: CHANNEL_M, color: BLAST, alpha: 0.55 * (1 - fade), cap: 'round' });
      g.circle(head.x, head.y, CHANNEL_M).fill({ color: HIT_FLASH, alpha: 1 - fade });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  private drawMarks(now: number): void {
    this.marksDrawnAt = now;
    this.marksCount = this.effects.marks.length;
    const g = this.marks.clear();
    for (const m of this.effects.marks) {
      const alpha = 0.8 * (1 - (now - m.startMs) / MARK_MS);
      if (alpha <= 0) continue;
      g.moveTo(m.at.x - MARK_M, m.at.y - MARK_M).lineTo(m.at.x + MARK_M, m.at.y + MARK_M);
      g.moveTo(m.at.x + MARK_M, m.at.y - MARK_M).lineTo(m.at.x - MARK_M, m.at.y + MARK_M);
      g.stroke({ width: 0.35, color: DEATH_MARK, alpha });
    }
  }
}
