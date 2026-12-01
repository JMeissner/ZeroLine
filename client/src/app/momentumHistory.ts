// The attacker's momentum once per game second of the assault, for the debrief's chart
// (plan M11.1, Decision 15). At most an hour of it; a new battle starts it empty.

/** One sample per second for an hour. */
export const MOMENTUM_CAP = 3600;

export class MomentumHistory {
  private readonly samples: number[] = [];

  /** The momentum at `second` of the assault: fills every second up to it (a snapshot can
   * cover several at 4x). */
  add(second: number, momentum: number): void {
    const until = Math.min(MOMENTUM_CAP - 1, Math.floor(second));
    while (this.samples.length <= until) this.samples.push(momentum);
  }

  values(): number[] {
    return [...this.samples];
  }
}
