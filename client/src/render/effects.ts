// Short-lived battlefield effects from presentation events: tracers, impacts, blasts and
// death marks. Pure (no Pixi), so timing and caps are testable; EffectLayer draws them.
import type { Look, TickEvents, Vec2 } from '../bridge/protocol';
import { arcApex, type Fall, shellArc } from './flights';

/** How long a tracer flies, by the weapon's look, ms. A lobbed shell flies its weapon's own
 * flight (`Effects`' `flights`); this is only its fallback. */
export const FLIGHT_MS: Record<Look, number> = { bullet: 150, shell: 220, rocket: 450, lob: 4000 };
/** The highest a lobbed shell's arc rises, m. */
export const LOB_APEX_M = 60;
/** How long a hit's flash or a miss's puff shows after the tracer lands, ms. */
export const IMPACT_MS = 250;
export const BLAST_MS = 600;
/** How long a blast running along a trench shows: it runs for the first part of it. */
export const CHANNEL_MS = 700;
export const CHANNEL_RUN = 0.5;
export const MARK_MS = 30_000;
/** At most this many tracers and marks live at once; the oldest go first. */
export const MAX_TRACERS = 800;
export const MAX_MARKS = 500;
export const MAX_BLASTS = 32;
export const MAX_CHANNELS = 64;

export type Tracer = {
  from: Vec2;
  to: Vec2;
  /** Where the impact shows: the target on a hit, a spot 1–3 m off it on a miss. */
  impact: Vec2;
  side: 0 | 1;
  look: Look;
  hit: boolean;
  startMs: number;
  /** How long it flies, ms. */
  flightMs: number;
};

export type Blast = { at: Vec2; radius: number; startMs: number };
/** A blast running along a stretch of trench, from where it entered to where it stopped. */
export type Channel = { from: Vec2; to: Vec2; startMs: number };
export type Mark = { at: Vec2; startMs: number };

/** Random numbers in [0, 1): the client's own, not the simulation's. */
export type Random = () => number;

export class Effects {
  readonly tracers: Tracer[] = [];
  readonly blasts: Blast[] = [];
  readonly channels: Channel[] = [];
  readonly marks: Mark[] = [];

  /** `wrecked(unit)`: whether a dead soldier of that unit leaves a wreck (drawn by
   * WreckLayer) instead of a mark. `flights`: by weapon, how long its shell flies, ms (a
   * mortar's; the others fly their look's `FLIGHT_MS`). */
  constructor(
    private readonly looks: readonly Look[],
    private readonly random: Random = Math.random,
    private readonly wrecked: (unit: number) => boolean = () => false,
    private readonly flights: readonly (number | undefined)[] = [],
  ) {}

  /**
   * Adds the effects of the steps behind a snapshot at `tick`, received at `nowMs`. Each
   * starts at its own step's time: the newest step's now, an older one `tickMs` earlier per
   * tick, so several steps in one snapshot don't fire at once.
   */
  add(events: readonly TickEvents[], tick: number, tickMs: number, nowMs: number): void {
    for (const step of events) {
      const startMs = nowMs - (tick - 1 - step.tick) * tickMs;
      for (const e of step.events) {
        switch (e.kind) {
          case 'shot': {
            const look = this.looks[e.weapon] ?? 'bullet';
            this.tracers.push({
              from: e.from,
              to: e.to,
              // A lobbed shell lands where the sim says; its blast is the sim's explosion.
              impact: e.hit || look === 'lob' ? e.to : this.near(e.to),
              side: e.side === 'defender' ? 0 : 1,
              look,
              hit: e.hit,
              startMs,
              flightMs: this.flights[e.weapon] ?? FLIGHT_MS[look],
            });
            break;
          }
          case 'explosion':
            this.blasts.push({ at: e.at, radius: e.radius, startMs });
            break;
          case 'channel':
            this.channels.push({ from: e.from, to: e.to, startMs });
            break;
          case 'killed':
            if (!this.wrecked(e.unit)) this.marks.push({ at: e.at, startMs });
            break;
          default:
            break;
        }
      }
    }
    trim(this.tracers, MAX_TRACERS);
    trim(this.blasts, MAX_BLASTS);
    trim(this.channels, MAX_CHANNELS);
    trim(this.marks, MAX_MARKS);
  }

  /** Drops what has finished by `nowMs`. */
  expire(nowMs: number): void {
    drop(this.tracers, (t) => nowMs - t.startMs > t.flightMs + IMPACT_MS);
    drop(this.blasts, (b) => nowMs - b.startMs > BLAST_MS);
    drop(this.channels, (c) => nowMs - c.startMs > CHANNEL_MS);
    drop(this.marks, (m) => nowMs - m.startMs > MARK_MS);
  }

  private near(p: Vec2): Vec2 {
    const angle = this.random() * Math.PI * 2;
    const distance = 1 + this.random() * 2;
    return { x: p.x + Math.cos(angle) * distance, y: p.y + Math.sin(angle) * distance };
  }
}

/** Keeps the newest `max`. */
function trim<T>(list: T[], max: number): void {
  if (list.length > max) list.splice(0, list.length - max);
}

/** Removes the leading items that are done (items are in start order, roughly). */
function drop<T>(list: T[], done: (item: T) => boolean): void {
  let n = 0;
  while (n < list.length && done(list[n] as T)) n++;
  if (n > 0) list.splice(0, n);
}

/** A tracer's head and tail at `nowMs`, or undefined once it has landed. */
export function tracerSegment(t: Tracer, nowMs: number, lengthM: number): { head: Vec2; tail: Vec2 } | undefined {
  const progress = (nowMs - t.startMs) / t.flightMs;
  if (progress < 0 || progress >= 1) return undefined;
  const dx = t.to.x - t.from.x;
  const dy = t.to.y - t.from.y;
  const distance = Math.hypot(dx, dy) || 1;
  const head = { x: t.from.x + dx * progress, y: t.from.y + dy * progress };
  const back = Math.min(lengthM, distance * progress) / distance;
  return { head, tail: { x: head.x - dx * back, y: head.y - dy * back } };
}

/** Where a lobbed shell is at `nowMs` on its arc from the mortar onto where it lands, or
 * undefined before it's fired and once it has landed. */
export function lobFall(t: Tracer, nowMs: number): Fall | undefined {
  const fraction = (nowMs - t.startMs) / t.flightMs;
  if (fraction < 0 || fraction >= 1) return undefined;
  return shellArc(t.from, t.to, arcApex(t.from, t.to, LOB_APEX_M), fraction);
}

/** How far a blast has run along its stretch of trench at `nowMs` (its head), and how faded it
 * is (0 fresh, 1 gone). */
export function channelRun(c: Channel, nowMs: number): { head: Vec2; fade: number } {
  const t = Math.min(1, Math.max(0, (nowMs - c.startMs) / CHANNEL_MS));
  const run = Math.min(1, t / CHANNEL_RUN);
  return { head: { x: c.from.x + (c.to.x - c.from.x) * run, y: c.from.y + (c.to.y - c.from.y) * run }, fade: t };
}
