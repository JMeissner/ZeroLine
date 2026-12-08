import { describe, expect, it } from 'vitest';
import type { PresentationEvent, TickEvents } from '../bridge/protocol';
import { BLAST_MS, BLAST_RING_MS, blastLook, CHANNEL_MS, CHANNEL_RUN, channelRun, Effects, FLIGHT_MS, IMPACT_MS, LOB_APEX_M, lobFall, MAX_TRACERS, SCORCH_MS, scorchAlpha, scorchBlots, tracerSegment } from './effects';

const shot = (hit: boolean, weapon = 0): PresentationEvent => ({
  kind: 'shot',
  from: { x: 0, y: 0 },
  to: { x: 100, y: 0 },
  weapon,
  side: 'attacker',
  hit,
});

const effects = () => new Effects(['bullet', 'rocket'], () => 0.5);

describe('Effects', () => {
  it('starts each step at its own time', () => {
    const e = effects();
    const steps: TickEvents[] = [
      { tick: 8, events: [shot(true)] },
      { tick: 9, events: [shot(false, 1)] },
    ];
    // The snapshot is at tick 10: its newest step started at tick 9.
    e.add(steps, 10, 50, 1000);
    expect(e.tracers.map((t) => t.startMs)).toEqual([950, 1000]);
    expect(e.tracers.map((t) => t.look)).toEqual(['bullet', 'rocket']);
    expect(e.tracers[1]?.side).toBe(1);
  });

  it('lands a hit on the target and a miss a little off it', () => {
    const e = effects();
    e.add([{ tick: 0, events: [shot(true), shot(false)] }], 1, 50, 0);
    expect(e.tracers[0]?.impact).toEqual({ x: 100, y: 0 });
    const miss = e.tracers[1]?.impact ?? { x: 0, y: 0 };
    const off = Math.hypot(miss.x - 100, miss.y);
    expect(off).toBeGreaterThanOrEqual(1);
    expect(off).toBeLessThanOrEqual(3);
  });

  it('keeps blasts and marks, and drops what has finished', () => {
    const e = effects();
    const events: PresentationEvent[] = [
      shot(true),
      { kind: 'explosion', at: { x: 1, y: 2 }, radius: 10, from: { kind: 'mine', structure: 0 } },
      { kind: 'killed', at: { x: 3, y: 4 }, heading: 0, unit: 0, side: 'defender', by: { kind: 'blast', from: { kind: 'mine', structure: 0 } } },
    ];
    e.add([{ tick: 0, events }], 1, 50, 0);
    expect([e.tracers.length, e.blasts.length, e.marks.length]).toEqual([1, 1, 1]);
    e.expire(FLIGHT_MS.bullet + IMPACT_MS + 1);
    expect([e.tracers.length, e.blasts.length, e.marks.length]).toEqual([0, 1, 1]);
    e.expire(BLAST_MS + 1);
    expect([e.tracers.length, e.blasts.length, e.marks.length]).toEqual([0, 0, 1]);
  });

  it('leaves no mark where a vehicle died: its wreck is drawn instead', () => {
    const e = new Effects(['bullet'], () => 0.5, (unit) => unit === 5);
    const killed = (unit: number): PresentationEvent => ({ kind: 'killed', at: { x: 3, y: 4 }, heading: 0, unit, side: 'attacker', by: { kind: 'weapon', weapon: 0 } });
    e.add([{ tick: 0, events: [killed(0), killed(5)] }], 1, 50, 0);
    expect(e.marks.length).toBe(1);
  });

  it('caps the live tracers, dropping the oldest', () => {
    const e = effects();
    const many = Array.from({ length: MAX_TRACERS + 5 }, (_, i) => ({ tick: i, events: [shot(true)] }));
    e.add(many, MAX_TRACERS + 5, 1, 10_000);
    expect(e.tracers.length).toBe(MAX_TRACERS);
    expect(e.tracers[0]?.startMs).toBe(10_000 - (MAX_TRACERS - 1));
  });
});

describe('tracerSegment', () => {
  it('flies from the shooter to the target, a few meters long', () => {
    const e = effects();
    e.add([{ tick: 0, events: [shot(true)] }], 1, 50, 0);
    const t = e.tracers[0];
    if (!t) throw new Error('no tracer');
    const half = tracerSegment(t, FLIGHT_MS.bullet / 2, 6);
    expect(half?.head).toEqual({ x: 50, y: 0 });
    expect(half?.tail).toEqual({ x: 44, y: 0 });
    // Just fired: the tail doesn't reach back past the shooter.
    expect(tracerSegment(t, 1, 6)?.tail.x).toBeGreaterThanOrEqual(0);
    expect(tracerSegment(t, FLIGHT_MS.bullet, 6)).toBeUndefined();
  });
});

describe('a lobbed shell', () => {
  it("flies its weapon's flight on an arc and lands where the sim aimed it, miss or not", () => {
    const e = new Effects(['bullet', 'lob'], () => 0.5, () => false, [undefined, 4000]);
    e.add([{ tick: 0, events: [shot(false, 1)] }], 1, 50, 0);
    const t = e.tracers[0];
    if (!t) throw new Error('no tracer');
    expect(t.flightMs).toBe(4000);
    expect(t.impact).toEqual({ x: 100, y: 0 });
    const top = lobFall(t, 2000);
    // Seen from above it flies straight; its shadow falls away from it.
    expect(top?.body).toEqual({ x: 50, y: 0 });
    expect(top?.shadow.x).toBeGreaterThan(50);
    expect(top?.lift).toBeCloseTo(Math.min(LOB_APEX_M, 30));
    expect(lobFall(t, 3999)?.lift).toBeLessThan(1);
    expect(lobFall(t, 4000)).toBeUndefined();
    e.expire(4000 + IMPACT_MS + 1);
    expect(e.tracers).toEqual([]);
  });
});

describe('a blast running along a trench', () => {
  it('runs down its stretch, then fades and goes', () => {
    const e = effects();
    e.add([{ tick: 0, events: [{ kind: 'channel', from: { x: 0, y: 0 }, to: { x: 20, y: 0 } }] }], 1, 50, 0);
    const c = e.channels[0];
    expect(c).toBeDefined();
    if (!c) return;
    expect(channelRun(c, 0).head).toEqual({ x: 0, y: 0 });
    expect(channelRun(c, (CHANNEL_MS * CHANNEL_RUN) / 2).head.x).toBeCloseTo(10);
    expect(channelRun(c, CHANNEL_MS * CHANNEL_RUN).head).toEqual({ x: 20, y: 0 });
    e.expire(CHANNEL_MS + 1);
    expect(e.channels).toEqual([]);
  });
});

describe('a blast', () => {
  const blast = { at: { x: 40, y: 60 }, radius: 8, startMs: 1000 };

  it('flashes, burns and rings out to its radius, then only its smoke hangs', () => {
    const fresh = blastLook(blast, 1000);
    expect(fresh.core?.alpha).toBe(1);
    expect(fresh.fire.length).toBeGreaterThan(1);
    expect(fresh.ring?.radius).toBeCloseTo(8 * 0.3);
    const later = blastLook(blast, 1000 + BLAST_RING_MS * 0.9);
    expect(later.core).toBeUndefined();
    expect(later.ring?.radius).toBeGreaterThan(8 * 0.9);
    const smoking = blastLook(blast, 1000 + BLAST_RING_MS + 100);
    expect([smoking.core, smoking.ring]).toEqual([undefined, undefined]);
    expect(smoking.fire).toEqual([]);
    expect(smoking.smoke.every((p) => p.alpha > 0)).toBe(true);
    expect(blastLook(blast, 1000 + BLAST_MS).smoke.every((p) => p.alpha === 0)).toBe(true);
  });

  it('throws its smoke the same way every frame, spreading', () => {
    const a = blastLook(blast, 1500).smoke;
    const b = blastLook(blast, 2500).smoke;
    expect(a).toHaveLength(b.length);
    a.forEach((p, i) => {
      const q = b[i]!;
      // Same direction from the middle, farther out and bigger.
      const angle = (v: { x: number; y: number }) => Math.atan2(v.y - 60, v.x - 40);
      expect(angle(q.at)).toBeCloseTo(angle(p.at));
      expect(Math.hypot(q.at.x - 40, q.at.y - 60)).toBeGreaterThan(Math.hypot(p.at.x - 40, p.at.y - 60));
      expect(q.radius).toBeGreaterThan(p.radius);
    });
  });

  it('leaves a scorch that fades, kept after the blast is gone', () => {
    const e = new Effects(['bullet']);
    e.add([{ tick: 0, events: [{ kind: 'explosion', at: { x: 1, y: 2 }, radius: 8, from: { kind: 'mine', structure: 0 } }] }], 1, 50, 0);
    e.expire(BLAST_MS + 1);
    expect([e.blasts.length, e.scorches.length]).toEqual([0, 1]);
    const s = e.scorches[0]!;
    expect(scorchAlpha(s, 0)).toBe(1);
    // A small ragged blot, inside the blast's radius.
    for (const b of scorchBlots(s)) expect(Math.hypot(b.at.x - 1, b.at.y - 2) + b.radius).toBeLessThan(8 * 0.5);
    expect(scorchAlpha(s, SCORCH_MS / 2)).toBeCloseTo(0.5);
    e.expire(SCORCH_MS + 1);
    expect(e.scorches).toEqual([]);
  });
});
