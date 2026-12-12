import { Container, Graphics, Text } from 'pixi.js';
import type { Catalog, Vec2 } from '../bridge/protocol';
import { type EffectView, Side, type StrikeView, type Viewer } from '../bridge/snapshot';
import { arrowPolygon } from './intel';
import type { Frame, Layer, MarkAim, MarkShape } from './Layer';
import {
  AIM_PATH,
  AIM_RANGE,
  AIM_READY,
  AIM_WAITING,
  AIR_ENTRY,
  AIR_THREAT,
  INK,
  LABEL_HALO,
  PREVIEW_BLOCKED,
  PREVIEW_OK,
  REVEAL_ALPHA,
  STRIKE_FILL_ALPHA,
  STRIKE_TINT,
} from './palette';
import { closingRadius, corners, corridorPolygon, dashedArcs, dashedPath, wedgePolygon } from './strikes';

/** The simulation's fixed rate: the catalog's warning is in seconds. */
const TICKS_PER_SECOND = 20;
/** Line widths in screen px, constant at every zoom. */
const LINE_PX = 2;
const RING_PX = 1.5;
const REVEAL_PX = 1;
/** A radar sweep's beam turns once in this long, ms, and is this wide, rad (plan M21). */
const SWEEP_TURN_MS = 2400;
const SWEEP_BEAM = 0.5;
/** A waiting circle's dashes; a corridor's dashes and gaps, m. */
const CIRCLE_DASHES = 24;
const DASH_M = 6;
const GAP_M = 4;
/** The arrow at a line's end, m. */
const ARROW_HEAD = 12;
/** An air entry's marker, and the countdown by a building that's reloading, screen px. */
const ENTRY_PX = 9;
/** The ring round a known enemy AA squad while an air ability is aimed, screen px. */
const THREAT_PX = 11;
const TIMER_PX = 12;

/**
 * Abilities in flight (plan M9, Decision 9), from the snapshot: an area's warning circle in
 * the caster's side color, dashed while it waits, with a ring closing from the circle to
 * its center until the first impact, then a faint fill until the strike ends; a line's
 * corridor the same way, its closing ring a narrowing band, with an arrow at its end; a
 * lift's pickup (until the squad is aboard) and its spot, with the way between dashed (plan
 * M22). The
 * viewer's reveals as a thin circle while they last; its radar sweeps (plan M21) as a dashed
 * ring with a beam turning round it. And an ability tool's circle or
 * corridor under the pointer, with its aim (plan M15, Decision 11): each of the player's
 * buildings it comes from ringed (green when it could fire, amber with its countdown while
 * it reloads), each gun's reach dashed, a plane's way in from its air entry with the turn
 * onto the run (a drone's from its station), and the air entries; in prep the player's air
 * entries too. For an ability that flies, each known enemy AA that reaches its aircraft
 * ringed in red with its reach dashed, and the stretches of the way in they cover in red
 * (plan M19). Over the dots,
 * under the effects.
 */
export class StrikeLayer implements Layer {
  readonly container = new Container();
  private readonly g = new Graphics();
  private readonly timers: Text[] = [];
  /** How many strikes the last frame drew (the canvas's `data-strikes`, for the e2e tests). */
  drawn = 0;

  constructor(private readonly catalog: Catalog) {
    this.container.addChild(this.g);
  }

  update({ snapshot, marks, camera, time }: Frame): void {
    const g = this.g.clear();
    const px = 1 / camera.zoom;
    for (const e of snapshot?.effects ?? []) {
      if (e.kind === 'sweep') this.sweep(g, e, px, time.nowMs);
      else this.reveal(g, e, px);
    }
    const strikes = snapshot?.strikes ?? [];
    for (const s of strikes) this.strike(g, s, px);
    this.drawn = strikes.length;
    let timers = 0;
    if (marks.aim) timers = this.aim(g, marks.aim, px);
    else if (snapshot?.phase === 'prep') this.entries(g, this.playerEntries(snapshot.viewer), px);
    this.timers.forEach((t, i) => (t.visible = i < timers));
    if (marks.shape) this.preview(g, marks.shape, px);
  }

  /** The player's air entries, from the catalog. */
  private playerEntries(viewer: Viewer): Vec2[] {
    if (viewer === 'all') return [];
    const side = viewer === Side.Attacker ? 'attacker' : 'defender';
    return this.catalog.mission.abilities[side].airEntries.map((e) => e.at);
  }

  /** Draws `aim`; how many countdowns it shows. */
  private aim(g: Graphics, aim: MarkAim, px: number): number {
    let timers = 0;
    for (const a of aim.assets) {
      if (a.range !== undefined) {
        for (const [s, e] of dashedArcs(Math.max(24, Math.round(a.range / 12)))) {
          g.moveTo(a.at.x + Math.cos(s) * a.range, a.at.y + Math.sin(s) * a.range).arc(a.at.x, a.at.y, a.range, s, e);
        }
        g.stroke({ width: RING_PX * px, color: AIM_RANGE, alpha: a.usable ? 0.8 : 0.35 });
      }
      const color = a.usable ? AIM_READY : AIM_WAITING;
      g.circle(a.at.x, a.at.y, a.half + 3 * px).stroke({ width: LINE_PX * px, color });
      if (a.readyInTicks > 0 && a.ammo !== 0) {
        const t = this.timer(timers++);
        t.text = `${Math.ceil(a.readyInTicks / TICKS_PER_SECOND)} s`;
        t.position.set(a.at.x, a.at.y - a.half - 4 * px);
        t.scale.set(px);
      }
    }
    // Each known enemy AA: a ring round the squad itself, and its reach dashed (often past
    // the map's edge: the marked stretches of the way in say where it bites).
    for (const t of aim.threats) {
      g.circle(t.at.x, t.at.y, THREAT_PX * px).stroke({ width: LINE_PX * px, color: AIR_THREAT, alpha: 0.9 });
      for (const [s, e] of dashedArcs(Math.max(24, Math.min(96, Math.round(t.radius / 12))))) {
        g.moveTo(t.at.x + Math.cos(s) * t.radius, t.at.y + Math.sin(s) * t.radius).arc(t.at.x, t.at.y, t.radius, s, e);
      }
      g.stroke({ width: RING_PX * px, color: AIR_THREAT, alpha: 0.75 });
    }
    if (aim.path && aim.path.length > 1) {
      const [first, ...rest] = aim.path;
      g.moveTo(first!.x, first!.y);
      for (const p of rest) g.lineTo(p.x, p.y);
      g.stroke({ width: LINE_PX * px, color: AIM_PATH, alpha: 0.7 });
    }
    for (const span of aim.exposed) {
      const [first, ...rest] = span;
      if (!first) continue;
      g.moveTo(first.x, first.y);
      for (const p of rest) g.lineTo(p.x, p.y);
      g.stroke({ width: 2 * LINE_PX * px, color: AIR_THREAT, alpha: 0.9 });
    }
    this.entries(g, aim.entries, px);
    return timers;
  }

  /** Each air entry as a small plane-shaped arrow at the map's edge. */
  private entries(g: Graphics, entries: readonly Vec2[], px: number): void {
    const r = ENTRY_PX * px;
    for (const e of entries) {
      g.poly([e.x, e.y - r, e.x + r, e.y + r * 0.4, e.x, e.y, e.x - r, e.y + r * 0.4]).fill({ color: AIR_ENTRY, alpha: 0.85 });
    }
  }

  private timer(i: number): Text {
    let t = this.timers[i];
    if (!t) {
      t = new Text({
        text: '',
        anchor: { x: 0.5, y: 1 },
        style: { fontFamily: 'system-ui, sans-serif', fontSize: TIMER_PX, fill: INK, fontWeight: '700', stroke: { color: LABEL_HALO, width: 3, alpha: 0.85, join: 'round' } },
      });
      this.timers.push(t);
      this.container.addChild(t);
    }
    return t;
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  private strike(g: Graphics, s: StrikeView, px: number): void {
    const ability = this.catalog.abilities[s.def];
    if (!ability) return;
    const color = STRIKE_TINT[s.side];
    const waiting = s.firstInTicks > 0;
    const warning = ability.warning * TICKS_PER_SECOND;
    if (ability.target.kind === 'area') {
      const { radius } = ability.target;
      const { x, y } = s.from;
      if (waiting) {
        for (const [a, b] of dashedArcs(CIRCLE_DASHES)) {
          g.moveTo(x + Math.cos(a) * radius, y + Math.sin(a) * radius).arc(x, y, radius, a, b);
        }
        g.stroke({ width: LINE_PX * px, color });
        g.circle(x, y, closingRadius(radius, s.firstInTicks, warning)).stroke({ width: RING_PX * px, color, alpha: 0.8 });
      } else {
        g.circle(x, y, radius).fill({ color, alpha: STRIKE_FILL_ALPHA }).stroke({ width: LINE_PX * px, color, alpha: 0.6 });
      }
      return;
    }
    if (ability.target.kind === 'lift') {
      this.lift(g, s, ability.target.radius / 2, px, waiting);
      return;
    }
    const { width } = ability.target;
    const polygon = corridorPolygon(s.from, s.to, width);
    if (polygon.length === 0) return;
    if (waiting) {
      for (const [a, b] of dashedPath(corners(polygon), DASH_M, GAP_M, true)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
      g.stroke({ width: LINE_PX * px, color });
      const band = corridorPolygon(s.from, s.to, closingRadius(width, s.firstInTicks, warning));
      if (band.length > 0) g.poly(band).stroke({ width: RING_PX * px, color, alpha: 0.8 });
    } else {
      g.poly(polygon).fill({ color, alpha: STRIKE_FILL_ALPHA }).stroke({ width: LINE_PX * px, color, alpha: 0.6 });
    }
    const length = Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y);
    const t = Math.max(0, (length - ARROW_HEAD) / length);
    const neck = { x: s.from.x + (s.to.x - s.from.x) * t, y: s.from.y + (s.to.y - s.from.y) * t };
    g.poly(arrowPolygon(neck, s.to, width / 2, ARROW_HEAD)).fill({ color, alpha: 0.8 });
  }

  /** A lift: its spot ringed, dashed while the squad waits; its pickup too until then; the way
   * between them. */
  private lift(g: Graphics, s: StrikeView, radius: number, px: number, waiting: boolean): void {
    const color = STRIKE_TINT[s.side];
    for (const at of waiting ? [s.from, s.to] : [s.to]) {
      for (const [a, b] of dashedArcs(CIRCLE_DASHES)) {
        g.moveTo(at.x + Math.cos(a) * radius, at.y + Math.sin(a) * radius).arc(at.x, at.y, radius, a, b);
      }
    }
    for (const [a, b] of dashedPath([s.from, s.to], DASH_M, GAP_M, false)) g.moveTo(a.x, a.y).lineTo(b.x, b.y);
    g.stroke({ width: LINE_PX * px, color, alpha: waiting ? 1 : 0.6 });
  }

  /** A radar sweep (plan M21): its ring dashed, and a beam turning round it. */
  private sweep(g: Graphics, e: EffectView, px: number, nowMs: number): void {
    const color = STRIKE_TINT[e.side];
    const { x, y } = e.at;
    for (const [a, b] of dashedArcs(Math.max(24, Math.min(96, Math.round(e.radius / 12))))) {
      g.moveTo(x + Math.cos(a) * e.radius, y + Math.sin(a) * e.radius).arc(x, y, e.radius, a, b);
    }
    g.stroke({ width: REVEAL_PX * px, color, alpha: REVEAL_ALPHA });
    const turn = ((nowMs % SWEEP_TURN_MS) / SWEEP_TURN_MS) * 2 * Math.PI;
    g.moveTo(x, y).arc(x, y, e.radius, turn - SWEEP_BEAM, turn).lineTo(x, y).fill({ color, alpha: 0.12 });
    g.moveTo(x, y).lineTo(x + Math.cos(turn) * e.radius, y + Math.sin(turn) * e.radius).stroke({ width: REVEAL_PX * px, color, alpha: REVEAL_ALPHA });
  }

  private reveal(g: Graphics, e: EffectView, px: number): void {
    g.circle(e.at.x, e.at.y, e.radius).stroke({ width: REVEAL_PX * px, color: STRIKE_TINT[e.side], alpha: REVEAL_ALPHA });
  }

  private preview(g: Graphics, shape: MarkShape, px: number): void {
    if (shape.kind === 'window') return;
    const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
    if (shape.kind === 'circle') {
      g.circle(shape.center.x, shape.center.y, shape.radius)
        .fill({ color, alpha: 0.12 })
        .stroke({ width: LINE_PX * px, color });
    } else if (shape.kind === 'corridor') {
      const polygon = corridorPolygon(shape.from, shape.to, shape.width);
      if (polygon.length > 0) g.poly(polygon).fill({ color, alpha: 0.12 }).stroke({ width: LINE_PX * px, color });
    } else if (shape.kind === 'arc') {
      g.poly(wedgePolygon(shape.center, shape.toward, shape.arc, shape.range))
        .fill({ color, alpha: 0.12 })
        .stroke({ width: LINE_PX * px, color });
    }
  }
}
