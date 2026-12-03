// The ability sections of a snapshot (v11): the viewer's command points and abilities, every
// strike in flight (in every view: the telegraph), the viewer's effects (reveals), and the
// impacts landing in the next 1.5 s (in every view).
import type { SnapshotLayout, Vec2 } from './protocol';
import type { Side } from './side';

/** The viewer's command points (all 0 for the `all` view). */
export type CommandView = {
  points: number;
  max: number;
  /** Toward the next point, 0–1. */
  progress: number;
};

/** One of the viewer's abilities, in the mission's order. */
export type AbilityView = {
  /** Index into the catalog's abilities. */
  def: number;
  /** Ticks until it's ready (0: now). */
  readyInTicks: number;
};

/** An ability in flight: its warning circle (`from` = `to`) or corridor (`from` → `to`). */
export type StrikeView = {
  side: Side;
  /** Index into the catalog's abilities. */
  def: number;
  from: Vec2;
  to: Vec2;
  /** Ticks to its first impact (0 once it's landing). */
  firstInTicks: number;
  /** Ticks to its end. */
  endInTicks: number;
};

/** One of the viewer's effects: a reveal around `at`. */
export type EffectView = { kind: 'reveal'; side: Side; at: Vec2; radius: number; endInTicks: number };

/** An impact landing soon: where, when, and whose strike (its index in `strikes`). */
export type IncomingView = { strike: number; at: Vec2; inTicks: number };

export const NO_COMMAND: CommandView = { points: 0, max: 0, progress: 0 };

/** How many records each ability section holds. */
export type AbilityCounts = { abilities: number; strikes: number; effects: number; incoming: number };

/** The ability, strike, effect and incoming records, starting at `at`. */
export function decodeAbilitySections(
  view: DataView,
  layout: SnapshotLayout,
  at: number,
  counts: AbilityCounts,
): { abilities: AbilityView[]; strikes: StrikeView[]; effects: EffectView[]; incoming: IncomingView[] } {
  const { ability, strike, effect, incoming: record } = layout;
  const { abilities: abilityCount, strikes: strikeCount, effects: effectCount, incoming: incomingCount } = counts;
  const word = (offset: number) => view.getUint32(offset, true);
  const float = (offset: number) => view.getFloat32(offset, true);
  const strikesAt = at + abilityCount * ability.stride;
  const effectsAt = strikesAt + strikeCount * strike.stride;
  const abilities: AbilityView[] = [];
  for (let i = 0; i < abilityCount; i++) {
    const a = at + i * ability.stride;
    abilities.push({ def: word(a + ability.def), readyInTicks: word(a + ability.ready) });
  }
  const strikes: StrikeView[] = [];
  for (let i = 0; i < strikeCount; i++) {
    const s = strikesAt + i * strike.stride;
    const info = word(s + strike.info);
    strikes.push({
      side: (info & 0xff) as Side,
      def: (info >>> 8) & 0xffff,
      from: { x: float(s + strike.fromX), y: float(s + strike.fromY) },
      to: { x: float(s + strike.toX), y: float(s + strike.toY) },
      firstInTicks: word(s + strike.first),
      endInTicks: word(s + strike.end),
    });
  }
  const effects: EffectView[] = [];
  for (let i = 0; i < effectCount; i++) {
    const e = effectsAt + i * effect.stride;
    const info = word(e + effect.info);
    // Kind 1 (a reveal) is the only kind there is.
    effects.push({
      kind: 'reveal',
      side: ((info >>> 8) & 0xff) as Side,
      at: { x: float(e + effect.x), y: float(e + effect.y) },
      radius: float(e + effect.radius),
      endInTicks: word(e + effect.end),
    });
  }
  const incomingAt = effectsAt + effectCount * effect.stride;
  const incoming: IncomingView[] = [];
  for (let i = 0; i < incomingCount; i++) {
    const r = incomingAt + i * record.stride;
    incoming.push({ strike: word(r + record.strike), at: { x: float(r + record.x), y: float(r + record.y) }, inTicks: word(r + record.ticks) });
  }
  return { abilities, strikes, effects, incoming };
}
