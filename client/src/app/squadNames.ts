// Squad names for the squad panel (plan M11.1, Decision 11): the player's squads numbered
// per unit in the order they were bought (`Rifle squad 3`). A squad keeps its number for
// the battle; a new battle numbers from 1 again.
import type { SquadRef } from '../bridge/protocol';
import type { Side, SquadView } from '../bridge/snapshot';

const key = (ref: SquadRef) => `${ref.index}:${ref.version}`;

export class SquadNames {
  private readonly numbers = new Map<string, number>();
  /** The last number given, per unit. */
  private readonly last = new Map<number, number>();

  /** Numbers the `player`'s squads not seen before, in the order of their refs. */
  update(squads: readonly SquadView[], player: Side): void {
    const fresh = squads
      .filter((s) => s.side === player && !this.numbers.has(key(s.ref)))
      .sort((a, b) => a.ref.index - b.ref.index || a.ref.version - b.ref.version);
    for (const squad of fresh) {
      const n = (this.last.get(squad.unit) ?? 0) + 1;
      this.last.set(squad.unit, n);
      this.numbers.set(key(squad.ref), n);
    }
  }

  /** `Rifle squad 3`; the unit's name alone for a squad without a number (the enemy's). */
  name(ref: SquadRef, unitName: string): string {
    const n = this.numbers.get(key(ref));
    return n === undefined ? unitName : `${unitName} ${n}`;
  }
}
