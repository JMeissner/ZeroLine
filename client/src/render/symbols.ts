// The map symbols when zoomed out (plan M11.3d, Decisions 6 and 7): squads grouped into
// stacks of NATO symbols, one per unit type. Own squads group by post (the zone or building
// they hold); the rest, and the enemy's, cluster by screen distance. Pure, so it's tested
// without Pixi; the battlefield draws it (`SymbolLayer`) and the tools click it (`app`).
import type { SquadRef, Vec2 } from '../bridge/protocol';
import type { Side, SquadView, Viewer } from '../bridge/snapshot';
import { flagSide } from './territory';

/** Below this zoom (px per m) symbols show, and clicks go to them. */
export const SYMBOL_ZOOM = 4;
/** Symbols fade in from `to` down to `from` (px per m). */
export const SYMBOL_FADE = { from: 3.6, to: 4.4 } as const;
/** Loose squads closer than this on screen share a stack, px. */
export const SYMBOL_CLUSTER_PX = 24;
/** One symbol's box, and the gap between a stack's symbols, screen px. */
export const SYMBOL_W = 26;
export const SYMBOL_H = 20;
export const SYMBOL_GAP = 2;

/** A box in screen px, relative to its stack's anchor. */
export type SymbolBox = { dx: number; dy: number; width: number; height: number };

/** One unit type in a stack: its squads (refs in store order) and their count. */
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

/** The stacks for these squads at `zoom` (px per m), seen as `viewer`. */
export function symbolStacks(squads: readonly SquadView[], zoom: number, viewer: Viewer): SymbolStack[] {
  const own = flagSide(viewer);
  const groups: { own: boolean; squads: SquadView[] }[] = [];
  const posts = new Map<string, SquadView[]>();
  const loose: SquadView[] = [];
  for (const squad of squads) {
    const { post } = squad;
    if (squad.side !== own || post.kind === 'none') {
      loose.push(squad);
      continue;
    }
    const key = post.kind === 'zone' ? `z${post.index}` : `b${post.building}`;
    let group = posts.get(key);
    if (!group) {
      group = [];
      posts.set(key, group);
      groups.push({ own: true, squads: group });
    }
    group.push(squad);
  }
  // Greedy, in squad order: a squad joins the first cluster of its side whose first squad
  // is close enough on screen.
  const reach = SYMBOL_CLUSTER_PX / zoom;
  const clusters: SquadView[][] = [];
  for (const squad of loose) {
    const near = clusters.find(([first]) => {
      if (!first || first.side !== squad.side) return false;
      return Math.hypot(first.centroid.x - squad.centroid.x, first.centroid.y - squad.centroid.y) < reach;
    });
    if (near) near.push(squad);
    else clusters.push([squad]);
  }
  for (const cluster of clusters) groups.push({ own: cluster[0]?.side === own, squads: cluster });
  return groups.map((g) => stack(g.squads, g.own));
}

function stack(squads: readonly SquadView[], own: boolean): SymbolStack {
  let x = 0;
  let y = 0;
  const byUnit = new Map<number, SymbolEntry>();
  for (const squad of squads) {
    x += squad.centroid.x;
    y += squad.centroid.y;
    let entry = byUnit.get(squad.unit);
    if (!entry) {
      entry = { unit: squad.unit, side: squad.side, squads: [], box: { dx: 0, dy: 0, width: SYMBOL_W, height: SYMBOL_H } };
      byUnit.set(squad.unit, entry);
    }
    entry.squads.push(squad.ref);
  }
  // In catalog order, stacked downward and centered on the anchor.
  const entries = [...byUnit.values()].sort((a, b) => a.unit - b.unit);
  const height = entries.length * SYMBOL_H + (entries.length - 1) * SYMBOL_GAP;
  entries.forEach((e, i) => {
    e.box = { dx: -SYMBOL_W / 2, dy: -height / 2 + i * (SYMBOL_H + SYMBOL_GAP), width: SYMBOL_W, height: SYMBOL_H };
  });
  const n = Math.max(1, squads.length);
  return { anchor: { x: x / n, y: y / n }, own, entries };
}
