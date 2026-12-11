// Short-lived battlefield effects from presentation events: tracers, impacts, blasts (and
// the scorched ground they leave) and death marks. Pure (no Pixi), so timing and caps are testable; EffectLayer draws them.
import type { Look, TickEvents, Vec2 } from '../bridge/protocol';
import { arcApex, type Fall, shellArc } from './flights';

/** How long a tracer flies, by the weapon's look, ms. A lobbed shell flies its weapon's own
 * flight (`Effects`' `flights`); this is only its fallback. */
export const FLIGHT_MS: Record<Look, number> = { bullet: 150, shell: 220, rocket: 450, lob: 4000, flak: 220, missile: 450 };
/** The highest a lobbed shell's arc rises, m. */
export const LOB_APEX_M = 60;
/** How long a hit's flash or a miss's puff shows after the tracer lands, ms. */
export const IMPACT_MS = 250;
/** A blast: its flash, its fireball and its ring are over in `BLAST_RING_MS`; the dust and
 * smoke it throws up hang until `BLAST_MS`. The scorch it leaves fades over `SCORCH_MS`. */
export const BLAST_RING_MS = 600;
export const BLAST_MS = 2600;
export const SCORCH_MS = 45_000;
/** How long a blast running along a trench shows: it runs for the first part of it. */
export const CHANNEL_MS = 700;
export const CHANNEL_RUN = 0.5;
export const MARK_MS = 30_000;
/** At most this many tracers and marks live at once; the oldest go first. */
export const MAX_TRACERS = 800;
export const MAX_MARKS = 500;
export const MAX_BLASTS = 96;
export const MAX_SCORCHES = 300;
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
/** Scorched ground where a blast was. */
export type Scorch = { at: Vec2; radius: number; startMs: number };
/** A blast running along a stretch of trench, from where it entered to where it stopped. */
export type Channel = { from: Vec2; to: Vec2; startMs: number };
export type Mark = { at: Vec2; startMs: number };

/** Random numbers in [0, 1): the client's own, not the simulation's. */
export type Random = () => number;

export class Effects {
  readonly tracers: Tracer[] = [];
  readonly blasts: Blast[] = [];
  readonly scorches: Scorch[] = [];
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
            this.scorches.push({ at: e.at, radius: e.radius, startMs });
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
    trim(this.scorches, MAX_SCORCHES);
    trim(this.channels, MAX_CHANNELS);
    trim(this.marks, MAX_MARKS);
  }

  /** Drops what has finished by `nowMs`. */
  expire(nowMs: number): void {
    drop(this.tracers, (t) => nowMs - t.startMs > t.flightMs + IMPACT_MS);
    drop(this.blasts, (b) => nowMs - b.startMs > BLAST_MS);
    drop(this.scorches, (b) => nowMs - b.startMs > SCORCH_MS);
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

/** One round shape of a blast: where, how big (m) and how strong (0–1). */
export type Round = { at: Vec2; radius: number; alpha: number };

/** How a blast looks at `nowMs`: a white-hot flash at its heart (none after its first
 * moments), a ragged fireball of a few blobs, its shock ring running out to its radius, and
 * puffs of dust and smoke of different sizes that rise round it, spread and thin. Its blobs
 * and puffs lie the same way every frame: their places come from where it is. */
export type BlastLook = { core: Round | undefined; fire: Round[]; ring: Round | undefined; smoke: Round[] };

const PUFFS = 6;
const FIRE_BLOBS = 4;

/** A number in [0, 1) that only depends on `at` and `i`: where a blast's blobs go. */
export function scatter(at: Vec2, i: number): number {
  const v = Math.sin(at.x * 12.9898 + at.y * 78.233 + i * 37.719) * 43758.5453;
  return v - Math.floor(v);
}

/** `n` points round `at`, each `out(k)` m from it, at angles that only depend on `at`. */
function around(at: Vec2, n: number, out: (k: number) => number): Vec2[] {
  const turn = scatter(at, 99) * 2 * Math.PI;
  return Array.from({ length: n }, (_, k) => {
    const angle = turn + ((k + 0.35 * scatter(at, k)) * 2 * Math.PI) / n;
    return { x: at.x + Math.cos(angle) * out(k), y: at.y + Math.sin(angle) * out(k) };
  });
}

export function blastLook(b: Blast, nowMs: number): BlastLook {
  const ms = nowMs - b.startMs;
  const t = Math.min(1, Math.max(0, ms / BLAST_RING_MS));
  const life = Math.min(1, Math.max(0, ms / BLAST_MS));
  const r = b.radius;
  const core = ms < BLAST_RING_MS * 0.2 ? { at: b.at, radius: r * (0.2 + 0.2 * (t / 0.2)), alpha: 1 - t / 0.2 } : undefined;
  const fire =
    t < 1
      ? around(b.at, FIRE_BLOBS, (k) => r * (0.1 + 0.14 * scatter(b.at, k + 10)) * (0.6 + 0.8 * t)).map((at, k) => ({
          at,
          radius: r * (0.2 + 0.12 * scatter(b.at, k + 20)) * (0.8 + 0.6 * t),
          alpha: 0.85 * (1 - t) ** 2,
        }))
      : [];
  const ring = t < 1 ? { at: b.at, radius: r * (0.3 + 0.75 * t), alpha: 0.7 * (1 - t) } : undefined;
  const spread = 1 - (1 - life) ** 2;
  const smoke = around(b.at, PUFFS, (k) => r * (0.1 + 0.32 * spread) * (0.5 + 0.7 * scatter(b.at, k + 30))).map((at, k) => ({
    at,
    radius: r * (0.14 + 0.3 * spread) * (0.6 + 0.6 * scatter(b.at, k + 40)),
    alpha: 0.38 * Math.min(1, ms / 120) * (1 - life),
  }));
  return { core, fire, ring, smoke };
}

/** How dark a scorch is at `nowMs` (0–1): darkest at first, gone after `SCORCH_MS`. */
export function scorchAlpha(s: Scorch, nowMs: number): number {
  const t = (nowMs - s.startMs) / SCORCH_MS;
  if (t < 0 || t >= 1) return 0;
  return 1 - t;
}

/** A scorch's shape: a ragged blot of soft blobs round a darker middle, its alphas at their
 * darkest (`scorchAlpha` fades them). */
export function scorchBlots(s: Scorch): Round[] {
  const r = s.radius;
  const blots = around(s.at, 5, (k) => r * (0.08 + 0.1 * scatter(s.at, k + 50))).map((at, k) => ({
    at,
    radius: r * (0.1 + 0.08 * scatter(s.at, k + 60)),
    alpha: 0.16,
  }));
  return [...blots, { at: s.at, radius: r * 0.12, alpha: 0.3 }];
}
