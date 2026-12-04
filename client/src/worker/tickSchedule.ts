// How many simulation ticks are due at a given real time. Pure: no timers, no wasm.
import type { Clock, ClockSpeed } from '../bridge/protocol';

/** The most ticks run in one wake-up. Beyond that the game slows instead of fast-forwarding. */
export const MAX_CATCH_UP = 8;

export class TickSchedule {
  private anchorMs: number;
  /** Ticks run before the anchor. */
  private anchorTicks = 0;
  private ticksRun = 0;
  private state: Clock['kind'] = 'running';

  constructor(
    nowMs: number,
    private readonly ticksPerSecond: number,
    private currentSpeed: ClockSpeed = 1,
  ) {
    this.anchorMs = nowMs;
  }

  get speed(): ClockSpeed {
    return this.currentSpeed;
  }

  get clock(): Clock {
    return { kind: this.state, speed: this.currentSpeed };
  }

  /** Real time between ticks at the current speed. */
  get tickMs(): number {
    return 1000 / (this.ticksPerSecond * this.currentSpeed);
  }

  /** Changes speed from `nowMs` on, without jumping the tick count. */
  setSpeed(speed: ClockSpeed, nowMs: number): void {
    this.currentSpeed = speed;
    this.reanchor(nowMs);
  }

  /** Stops the clock: nothing is due until `resume`. */
  pause(): void {
    this.state = 'paused';
  }

  /** Starts the clock again from `nowMs`: the time it stood still isn't made up. */
  resume(nowMs: number): void {
    if (this.state === 'running') return;
    this.state = 'running';
    this.reanchor(nowMs);
  }

  /** Returns how many ticks to run now, and counts them as run. */
  take(nowMs: number): number {
    if (this.state === 'paused') return 0;
    const due = this.anchorTicks + Math.floor((nowMs - this.anchorMs) / this.tickMs) - this.ticksRun;
    if (due <= 0) return 0;
    const ticks = Math.min(due, MAX_CATCH_UP);
    this.ticksRun += ticks;
    if (due > MAX_CATCH_UP) this.reanchor(nowMs);
    return ticks;
  }

  /** Real time until the next tick is due (infinite while paused). */
  msUntilNext(nowMs: number): number {
    if (this.state === 'paused') return Infinity;
    const nextAt = this.anchorMs + (this.ticksRun - this.anchorTicks + 1) * this.tickMs;
    return Math.max(0, nextAt - nowMs);
  }

  private reanchor(nowMs: number): void {
    this.anchorMs = nowMs;
    this.anchorTicks = this.ticksRun;
  }
}
