// The map symbols when zoomed out (plan M11.3d, Decisions 6 and 7): squads grouped into
// stacks of NATO symbols, one per unit type, each with its echelon above it: how many squads
// it stands for, as APP-6 marks it. Own squads group by post (the zone or building they
// hold), the rest one by one; then stacks of a side that would overlap on screen merge, so
// squads close together read as one stack. Pure, so it's tested without Pixi; the
// battlefield draws it (`SymbolLayer`) and the tools click it (`app`).
import type { Echelon } from '../content/unitSymbols';
import type { SquadRef, Vec2 } from '../bridge/protocol';
import type { Side, SquadView, Viewer } from '../bridge/snapshot';
import { flagSide } from './territory';

/** Below this zoom (px per m) symbols show, and clicks go to them. */
export const SYMBOL_ZOOM = 4;
/** Symbols fade in from `to` down to `from` (px per m). */
export const SYMBOL_FADE = { from: 3.6, to: 4.4 } as const;
/** One symbol's box, and the gap between a stack's symbols, screen px. */
export const SYMBOL_W = 26;
export const SYMBOL_H = 20;
export const SYMBOL_GAP = 2;
/** The room above each symbol's box for its echelon marks, screen px. */
export const ECHELON_H = 6;
/** Stacks closer than this to touching merge, screen px. */
export const STACK_MARGIN = 4;
/** The most squads the echelon spells out (as dots); above it, a count shows beside the frame. */
export const ECHELON_DOTS_MAX = 3;

/** A box in screen px, relative to its stack's anchor. */
export type SymbolBox = { dx: number; dy: number; width: number; height: number };

/** One unit type in a stack: its squads (refs in store order) and the frame's box. */
export type SymbolEntry = { unit: number; side: Side; squads: SquadRef[]; box: SymbolBox };

/** A stack of symbols at `anchor` (m): the mean of its squads' centroids. */
export type SymbolStack = { anchor: Vec2; own: boolean; entries: SymbolEntry[] };

/** How strongly symbols show at `zoom`: 1 below the fade, 0 above it. */
export function symbolAlpha(zoom: number): number {
  const { from, to } = SYMBOL_FADE;
  return Math.min(1, Math.max(0, (to - zoom) / (to - from)));
}

/** Whether symbols stand in for the squads at `zoom` (clicks go to them, silhouettes hide). */
export function symbolsOn(zoom: number): boolean {
  return zoom < SYMBOL_ZOOM;
}

/** The echelon a symbol of `squads` squads shows: one dot per squad up to three, then a
 * company's bar, and from ten a battalion's two. */
export function echelonOf(squads: number): Echelon {
  if (squads <= 1) return 'squad';
  if (squads === 2) return 'section';
  if (squads <= ECHELON_DOTS_MAX) return 'platoon';
  return squads < 10 ? 'company' : 'battalion';
}

/** The stacks for these squads at `zoom` (px per m), seen as `viewer`. */
export function symbolStacks(squads: readonly SquadView[], zoom: number, viewer: Viewer): SymbolStack[] {
  const own = flagSide(viewer);
  // Each group holds indices into `squads`, ascending: posts first, then the loose squads.
  const groups: number[][] = [];
  const loose: number[][] = [];
  const posts = new Map<string, number[]>();
  squads.forEach((squad, i) => {
    const { post } = squad;
    if (squad.side !== own || post.kind === 'none') {
      loose.push([i]);
      return;
    }
    const key = post.kind === 'zone' ? `z${post.index}` : `b${post.building}`;
    let group = posts.get(key);
    if (!group) {
      group = [];
      posts.set(key, group);
      groups.push(group);
    }
    group.push(i);
  });
  groups.push(...loose);
  const placed = groups.map((indices) => ({ indices, side: squads[indices[0] ?? -1]?.side, stack: stack(indices, squads, own) }));
  // Merge a side's stacks while any two would overlap on screen, the later into the earlier.
  for (let merged = true; merged; ) {
    merged = false;
    for (const a of placed) {
      for (let j = placed.indexOf(a) + 1; j < placed.length; ) {
        const b = placed[j];
        if (b && a.side === b.side && overlap(a.stack, b.stack, zoom)) {
          a.indices = [...a.indices, ...b.indices].sort((x, y) => x - y);
          a.stack = stack(a.indices, squads, own);
          placed.splice(j, 1);
          merged = true;
        } else {
          j++;
        }
      }
    }
  }
  return placed.map((p) => p.stack);
}

/** The height of a stack of `n` symbols with their echelons, screen px. */
function stackHeight(n: number): number {
  return n * (ECHELON_H + SYMBOL_H) + (n - 1) * SYMBOL_GAP;
}

/** Whether two stacks, centered on their anchors, come within `STACK_MARGIN` on screen. */
function overlap(a: SymbolStack, b: SymbolStack, zoom: number): boolean {
  const dx = Math.abs(a.anchor.x - b.anchor.x) * zoom;
  const dy = Math.abs(a.anchor.y - b.anchor.y) * zoom;
  const height = (stackHeight(a.entries.length) + stackHeight(b.entries.length)) / 2;
  return dx < SYMBOL_W + STACK_MARGIN && dy < height + STACK_MARGIN;
}

function stack(indices: readonly number[], squads: readonly SquadView[], own: Side): SymbolStack {
  let x = 0;
  let y = 0;
  const byUnit = new Map<number, SymbolEntry>();
  for (const i of indices) {
    const squad = squads[i];
    if (!squad) continue;
    x += squad.centroid.x;
    y += squad.centroid.y;
    let entry = byUnit.get(squad.unit);
    if (!entry) {
      entry = { unit: squad.unit, side: squad.side, squads: [], box: { dx: 0, dy: 0, width: SYMBOL_W, height: SYMBOL_H } };
      byUnit.set(squad.unit, entry);
    }
    entry.squads.push(squad.ref);
  }
  // In catalog order, stacked downward and centered on the anchor, each frame under its
  // echelon.
  const entries = [...byUnit.values()].sort((a, b) => a.unit - b.unit);
  const height = stackHeight(entries.length);
  entries.forEach((e, i) => {
    e.box = { dx: -SYMBOL_W / 2, dy: -height / 2 + i * (ECHELON_H + SYMBOL_H + SYMBOL_GAP) + ECHELON_H, width: SYMBOL_W, height: SYMBOL_H };
  });
  const n = Math.max(1, indices.length);
  const side = squads[indices[0] ?? -1]?.side;
  return { anchor: { x: x / n, y: y / n }, own: side === own, entries };
}
