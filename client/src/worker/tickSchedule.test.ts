import { describe, expect, it } from 'vitest';
import type { Speed } from '../bridge/protocol';
import { MAX_CATCH_UP, TickSchedule } from './tickSchedule';

const RATE = 20;

/** Runs a schedule from `fromMs` to `toMs`, waking every `stepMs`, and counts the ticks. */
function run(schedule: TickSchedule, fromMs: number, toMs: number, stepMs = 4): number {
  let ticks = 0;
  for (let t = fromMs; t <= toMs; t += stepMs) ticks += schedule.take(t);
  return ticks;
}

describe('TickSchedule', () => {
  it.each<[Speed, number]>([
    [0.5, 10],
    [1, 20],
    [2, 40],
    [4, 80],
  ])('runs %sx at %i ticks per second', (speed, expected) => {
    const schedule = new TickSchedule(0, RATE, speed);
    expect(run(schedule, 0, 1000)).toBe(expected);
    expect(schedule.tickMs).toBe(1000 / expected);
  });

  it('runs nothing before the first tick is due', () => {
    const schedule = new TickSchedule(1000, RATE);
    expect(schedule.take(1049)).toBe(0);
    expect(schedule.take(1050)).toBe(1);
    expect(schedule.take(1060)).toBe(0);
  });

  it('changes speed without jumping the tick count', () => {
    const schedule = new TickSchedule(0, RATE, 1);
    expect(run(schedule, 0, 1010)).toBe(20);
    schedule.setSpeed(4, 1010);
    expect(schedule.take(1010)).toBe(0);
    expect(run(schedule, 1014, 2010)).toBe(80);
  });

  it('caps the catch-up after a stall and then continues at the normal rate', () => {
    const schedule = new TickSchedule(0, RATE, 1);
    expect(schedule.take(5000)).toBe(MAX_CATCH_UP);
    expect(schedule.take(5001)).toBe(0);
    expect(run(schedule, 5004, 6000)).toBe(20);
  });

  it('tells how long to wait for the next tick', () => {
    const schedule = new TickSchedule(0, RATE, 2);
    expect(schedule.msUntilNext(0)).toBe(25);
    schedule.take(30);
    expect(schedule.msUntilNext(30)).toBe(20);
    expect(schedule.msUntilNext(80)).toBe(0);
  });
});
