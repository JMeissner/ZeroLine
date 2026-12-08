// An ability's buildings as the battlefield shows them (plan M15, Decision 11): how long one
// takes to reload and how many rounds it holds, from the catalog, and what's left of each.
// Pure, so it's tested without Pixi.
import type { Catalog } from '../bridge/protocol';

/** The simulation's fixed rate: the catalog's times are in seconds. */
const TICKS_PER_SECOND = 20;

/** What a building of one kind does: its reload (ticks) and its rounds (none: unlimited). */
export type AssetRules = { reloadTicks: number; rounds: number | undefined };

/** Per structure (catalog index): the rules of the first ability cast from it. */
export function assetRules(catalog: Catalog): Map<number, AssetRules> {
  const out = new Map<number, AssetRules>();
  for (const a of catalog.abilities) {
    for (const k of a.assets?.structures ?? []) {
      if (out.has(k)) continue;
      const ammo = a.assets?.ammo;
      out.set(k, { reloadTicks: a.cooldown * TICKS_PER_SECOND, rounds: ammo?.kind === 'rounds' ? ammo.count : undefined });
    }
  }
  return out;
}

/** How much of its reload is left, 0–1 (0: ready). */
export function reloadLeft(readyInTicks: number, reloadTicks: number): number {
  if (reloadTicks <= 0 || readyInTicks <= 0) return 0;
  return Math.min(1, readyInTicks / reloadTicks);
}

/** One pip per round it holds, full for each left; none for unlimited ammo. */
export function ammoPips(ammo: number | undefined, rounds: number | undefined): boolean[] {
  if (rounds === undefined || ammo === undefined) return [];
  return Array.from({ length: rounds }, (_, i) => i < ammo);
}
