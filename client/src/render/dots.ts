// How an agent's dot looks: its side's color (or the selected squad's), changed by its
// visual state. Pure, so it's tested without Pixi.
import type { SquadRef } from '../bridge/protocol';
import type { Side, Visual } from '../bridge/snapshot';
import { DOT_STATE, SELECTED_TINT, SIDE_TINT } from './palette';

export type DotLook = {
  tint: number;
  /** × the unit's dot size. */
  scale: number;
};

/** Each channel of `a` moved `t` of the way toward `b`. */
export function mix(a: number, b: number, t: number): number {
  let out = 0;
  for (const shift of [16, 8, 0]) {
    const x = (a >> shift) & 0xff;
    const y = (b >> shift) & 0xff;
    out |= Math.round(x + (y - x) * t) << shift;
  }
  return out;
}

/** The selected squads' slots, as `squadSlotOf` gives them for each agent. */
export function selectedSlots(squads: readonly SquadRef[]): ReadonlySet<number> {
  return new Set(squads.map((ref) => ref.index & 0xffff));
}

/** Suppressed: the side color dimmed. Pinned: darker and smaller (huddled). Routing: washed
 * toward white, so a running squad stands out against a steady one. */
export function dotLook(side: Side, visual: Visual, selected: boolean): DotLook {
  const base = (selected ? SELECTED_TINT : SIDE_TINT)[side];
  const state = DOT_STATE[visual];
  return { tint: mix(base, state.toward, state.amount), scale: state.scale };
}
