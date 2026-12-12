// What the HUD shows of a battle, from the catalog and the snapshots: the mission (phase,
// budget, palette, waves, what's placed), the abilities, the sectors,
// the squad counts and the tally of the fighting. Each returns a new view only when what's
// shown changed, so the store (and React) sees few writes.
import type { Catalog, MapDef, TickEvents } from '../bridge/protocol';
import { type AbilityView, Side, type Snapshot, type SquadView, sideOf } from '../bridge/snapshot';
import {
  type AbilityItem,
  type BattleView,
  type MissionView,
  NO_SQUADS,
  type PaletteItem,
  type PerSide,
  type PlacedView,
  type SectorState,
  type SquadCounts,
} from '../state/store';
import { cheapest, structureCost } from '../tools/structures';
import { priceText, structureCard, unitCard } from './cardText';

/** The simulation's fixed rate (architecture §2.2). */
export const TICKS_PER_SECOND = 20;

/** The mission as the HUD shows it: the palette from the catalog, the phase, budget and
 * what's placed from the snapshots, and the assault's clock from the tick it started at. */
export class MissionTracker {
  private units: PaletteItem[] = [];
  private structures: PaletteItem[] = [];
  private total = 0;
  private keep: number[] = [];
  private catalog: Catalog | undefined;
  /** The tick the assault started at, once known. */
  private since: number | undefined;
  private shown: MissionView | undefined;

  /** The catalog, and the map's cell size (m) the structures are measured in. */
  setCatalog(catalog: Catalog, cellSize: number): void {
    this.catalog = catalog;
    this.total = catalog.mission.budget;
    this.keep = catalog.mission.objective?.keep ?? [];
    const unitLimits = new Map(catalog.mission.unitLimits);
    this.units = catalog.mission.units.flatMap((i) => {
      const unit = catalog.units[i];
      if (!unit) return [];
      const card = unitCard(unit, catalog.weapons[unit.weapon]);
      const most = unitLimits.get(i);
      const limit = most === undefined ? {} : { limit: { most, have: 0 } };
      return [{ index: i, id: unit.id, name: unit.name, cost: unit.cost, price: String(unit.cost), soldiers: unit.squadSize, shape: unit.mobility.kind === 'emplaced' ? ('gun' as const) : ('squad' as const), card, ...limit }];
    });
    const limits = new Map(catalog.mission.limits);
    this.structures = catalog.mission.structures.flatMap((i) => {
      const s = catalog.structures[i];
      if (!s) return [];
      const most = limits.get(i);
      const limit = most === undefined ? {} : { limit: { most, have: 0 } };
      return [{ index: i, id: s.id, name: s.name, cost: cheapest(s), price: priceText(s, cellSize), soldiers: 0, shape: s.shape.kind, card: structureCard(s, cellSize, catalog.movementClasses), ...limit }];
    });
  }

  /** Each limited item of `items` with how many the viewer has now. */
  private limited(items: PaletteItem[], have: (index: number) => number): PaletteItem[] {
    return items.map((item) => {
      if (!item.limit) return item;
      const now = have(item.index);
      return now === item.limit.have ? item : { ...item, limit: { most: item.limit.most, have: now } };
    });
  }

  /** Game seconds of the assault at `tick` (0 before it started). */
  secondsAt(tick: number): number {
    return this.since === undefined ? 0 : Math.max(0, Math.floor((tick - this.since) / TICKS_PER_SECOND));
  }

  /** The new view, or undefined if nothing the HUD shows changed. */
  add(snapshot: Snapshot, events: readonly TickEvents[]): MissionView | undefined {
    for (const { tick, events: list } of events) {
      if (list.some((e) => e.kind === 'assaultStarted')) this.since = tick;
    }
    // A battle that starts in the assault has run since tick 0.
    if (snapshot.phase === 'assault' && this.since === undefined) this.since = 0;
    const seconds = this.since === undefined ? 0 : Math.floor((snapshot.tick - this.since) / TICKS_PER_SECOND);
    const { arrived, total, nextInTicks } = snapshot.waves;
    const viewer = snapshot.viewer === 'all' ? Side.Defender : snapshot.viewer;
    const next: MissionView = {
      phase: snapshot.phase,
      budget: snapshot.supplies.left,
      total: this.total,
      units: this.limited(this.units, (unit) => snapshot.squads.filter((s) => s.side === viewer && s.unit === unit).length),
      structures: this.limited(this.structures, (def) => snapshot.structures.filter((s) => s.side === viewer && s.def === def).length),
      assaultSeconds: seconds,
      zones: snapshot.zones.length,
      momentum: snapshot.momentum,
      waves: { arrived, total, nextSeconds: nextInTicks === undefined ? undefined : Math.ceil(nextInTicks / TICKS_PER_SECOND) },
      placed: this.placed(snapshot),
      keep: this.keep,
    };
    const shown = this.shown;
    const same =
      shown !== undefined &&
      shown.phase === next.phase &&
      shown.budget === next.budget &&
      shown.assaultSeconds === next.assaultSeconds &&
      shown.zones === next.zones &&
      shown.momentum === next.momentum &&
      JSON.stringify(shown.waves) === JSON.stringify(next.waves) &&
      shown.units.every((u, i) => u.limit?.have === next.units[i]?.limit?.have) &&
      shown.structures.every((s, i) => s.limit?.have === next.structures[i]?.limit?.have) &&
      JSON.stringify(shown.placed) === JSON.stringify(next.placed);
    if (same) return undefined;
    this.shown = next;
    return next;
  }

  /** The viewer's squads and the structures it bought (not what the mission placed, like its
   * command post), priced from the catalog. */
  private placed(snapshot: Snapshot): PlacedView {
    const viewer = snapshot.viewer === 'all' ? Side.Defender : snapshot.viewer;
    const squads = snapshot.squads.filter((s) => s.side === viewer);
    const structures = snapshot.structures.filter((s) => s.side === viewer && this.structures.some((item) => item.index === s.def));
    return {
      squads: squads.length,
      squadCost: squads.reduce((sum, s) => sum + (this.catalog?.units[s.unit]?.cost ?? 0), 0),
      structures: structures.length,
      structureCost: structures.reduce((sum, s) => {
        const def = this.catalog?.structures[s.def];
        return sum + (def ? structureCost(def, s) : 0);
      }, 0),
    };
  }
}

/** The viewer's abilities, named from the catalog, ready in whole game seconds, with their
 * buildings and why one can't be cast. */
export function abilityItems(snapshot: Snapshot, catalog: Catalog): AbilityItem[] {
  return snapshot.abilities.map((a) => {
    const def = catalog.abilities[a.def];
    return {
      index: a.def,
      id: def?.id ?? '',
      name: def?.name ?? `ability ${a.def}`,
      readySeconds: Math.ceil(a.readyInTicks / TICKS_PER_SECOND),
      cooldown: def?.cooldown ?? 0,
      assets: def?.assets ? { ready: a.assetsReady, standing: a.assets, ammo: a.ammo } : undefined,
      blocked: blockedText(a, catalog),
    };
  });
}

/** Why an ability can't be cast at all, as the sim says it (`orders/abilities.rs`): no
 * building (one to build, or none left), or every gun empty. */
export function blockedText(a: Pick<AbilityView, 'def' | 'availability'>, catalog: Catalog): string | undefined {
  const kinds = catalog.abilities[a.def]?.assets?.structures ?? [];
  const name = catalog.structures[kinds[0] ?? -1]?.name ?? 'building';
  switch (a.availability) {
    case 'noAsset':
      return kinds.some((k) => catalog.mission.structures.includes(k)) ? `Build ${/^[aeiou]/i.test(name) ? 'an' : 'a'} ${name} first` : `No ${name} left`;
    case 'empty':
      return `Your ${name}s are out of ammo`;
    default:
      return undefined;
  }
}

/** Each sector's holder, named from the map. */
export function sectorStates(snapshot: Snapshot, map: MapDef): SectorState[] {
  return snapshot.sectors.map((s, i) => ({
    name: map.sectors[i]?.name ?? `Sector ${i}`,
    holder: s.holder === Side.Attacker ? 'attacker' : 'defender',
    contested: s.contested,
  }));
}

export function countSquads(squads: readonly SquadView[]): SquadCounts {
  const counts = { ...NO_SQUADS, total: squads.length };
  for (const squad of squads) counts[squad.status] += 1;
  return counts;
}

export function sideIndex(side: 'defender' | 'attacker'): 0 | 1 {
  return side === 'defender' ? 0 : 1;
}

/** Kills so far, and shots over the last game second, from the events; agents per side
 * from the snapshot. */
export class BattleTally {
  private killed: [number, number] = [0, 0];
  /** Shots per tick, for the last game second. */
  private shots: { tick: number; count: number }[] = [];

  add(snapshot: Snapshot, events: readonly TickEvents[]): BattleView {
    for (const { tick, events: list } of events) {
      let count = 0;
      for (const e of list) {
        if (e.kind === 'shot') count += 1;
        else if (e.kind === 'killed') this.killed[sideIndex(e.side)] += 1;
      }
      if (count > 0) this.shots.push({ tick, count });
    }
    this.shots = this.shots.filter((s) => s.tick > snapshot.tick - 1 - TICKS_PER_SECOND);
    return {
      seen: seenPerSide(snapshot),
      killed: [this.killed[0], this.killed[1]],
      shotsPerSecond: this.shots.reduce((sum, s) => sum + s.count, 0),
    };
  }
}

function seenPerSide(snapshot: Snapshot): PerSide {
  const seen: [number, number] = [0, 0];
  const { words, fields } = snapshot;
  for (let i = 0; i < snapshot.agentCount; i++) {
    seen[sideOf(words[i * fields.stride + fields.style] ?? 0) === Side.Attacker ? 1 : 0] += 1;
  }
  return seen;
}
