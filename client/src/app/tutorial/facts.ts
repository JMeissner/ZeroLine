// What the tutorial's runner knows of the battle (plan M12, Step 3): the facts of each
// snapshot and the events since the last one, for the player's side. `holds` decides a
// step's facts and `matches` whether a command is the one a step asks for; both pure.
import type { Grid } from '../../bridge/mapGrid';
import type { CellArea, Command, Layout, MapDef, Order, Target, TickEvents, Vec2, ZoneRef } from '../../bridge/protocol';
import { type IntelView, type Phase, Side, type Snapshot, type SquadStatus } from '../../bridge/snapshot';
import type { SquadRef } from '../../bridge/protocol';
import { sectorAt } from '../strikeText';
import type { Fact, OrderMatch, Place } from './script';

/** One of the player's squads. */
export type OwnSquad = { ref: SquadRef; unit: number; status: SquadStatus; centroid: Vec2 };

export type TutorialFacts = {
  tick: number;
  phase: Phase;
  intel: IntelView;
  squads: OwnSquad[];
  /** The player's zones, for the orders that name one. */
  zones: { ref: ZoneRef; area: CellArea }[];
  /** The sectors the player held at the start and doesn't now, in map order. */
  lost: number[];
  /** Of those, the one lost last. */
  lastLost: number | undefined;
  /** Sectors that changed hands in the steps since the last snapshot. */
  taken: { sector: number; by: 'attacker' | 'defender' }[];
  /** The player's strikes in flight: the ability, and whether it's landing. */
  strikes: { ability: number; landing: boolean }[];
  /** The bridges the player has wired that still stand, by index in the map. */
  wired: number[];
  /** The player's commands the sim refused since the last snapshot. */
  rejected: { command: Command; reason: string }[];
};

/** Builds the facts of one battle: it remembers the starting ground and the last sector
 * lost. A new battle needs a new one. */
export class FactLog {
  private starting: Side[] | undefined;
  private lastLost: number | undefined;

  read(snapshot: Snapshot, steps: readonly TickEvents[], player: 'defender' | 'attacker' = 'defender'): TutorialFacts {
    const side = player === 'attacker' ? Side.Attacker : Side.Defender;
    this.starting ??= snapshot.sectors.map((s) => s.holder);
    const events = steps.flatMap((s) => s.events);
    const taken = events.flatMap((e) => (e.kind === 'sectorTaken' ? [{ sector: e.sector, by: e.by }] : []));
    const lost = this.starting.flatMap((holder, i) => (holder === side && snapshot.sectors[i]?.holder !== side ? [i] : []));
    for (const t of taken) if (t.by !== player && lost.includes(t.sector)) this.lastLost = t.sector;
    if (this.lastLost === undefined || !lost.includes(this.lastLost)) this.lastLost = lost.at(-1);
    return {
      tick: snapshot.tick,
      phase: snapshot.phase,
      intel: snapshot.intel,
      squads: snapshot.squads.filter((s) => s.side === side).map((s) => ({ ref: s.ref, unit: s.unit, status: s.status, centroid: s.centroid })),
      zones: snapshot.zones.map((z) => ({ ref: z.ref, area: z.area })),
      lost,
      lastLost: this.lastLost,
      taken,
      strikes: snapshot.strikes.filter((s) => s.side === side).map((s) => ({ ability: s.def, landing: s.firstInTicks === 0 })),
      wired: snapshot.destructibles.flatMap((d, i) => (d.wiring >= 1 && !d.destroyed ? [i] : [])),
      rejected: events.flatMap((e) => (e.kind === 'commandRejected' ? [{ command: e.command, reason: e.reason }] : [])),
    };
  }
}

/** What a step's facts are judged against: the step's own accepted order, if any. */
export type StepContext = { order: Order | undefined };

/** Whether `fact` holds in `facts` (the latest snapshot and the events since the one
 * before). `sectorTaken` counts the events, so a wait must look at every snapshot. */
export function holds(fact: Fact, facts: TutorialFacts, step: StepContext): boolean {
  switch (fact.kind) {
    case 'report':
      return facts.intel.kind === fact.report && (fact.sector === undefined || facts.intel.sector === fact.sector);
    case 'sectorTaken':
      return facts.taken.some((t) => t.by === fact.by && (fact.sector === undefined || t.sector === sectorOf(fact.sector, facts)));
    case 'squadStatus':
      return facts.squads.some((s) => s.status === fact.status);
    case 'wired':
      return facts.wired.includes(fact.bridge);
    case 'impacts': {
      const order = step.order;
      if (order?.kind !== 'useAbility') return false;
      return !facts.strikes.some((s) => s.ability === order.ability && !s.landing);
    }
    case 'arrived': {
      const order = step.order;
      if (order?.kind !== 'advance' && order?.kind !== 'assault' && order?.kind !== 'relocate') return false;
      const squad = facts.squads.find((s) => s.ref.index === order.squad.index && s.ref.version === order.squad.version);
      return squad === undefined || ARRIVED.includes(squad.status);
    }
    case 'sectorLost':
      return facts.lost.length > 0;
    case 'ownSquads':
      return facts.squads.some((s) => fact.unit === undefined || s.unit === fact.unit);
    case 'resolved':
      return facts.phase === 'resolved';
    case 'not':
      return !holds(fact.fact, facts, step);
    case 'all':
      return fact.facts.every((f) => holds(f, facts, step));
  }
}

/** The statuses of a squad that got where it was sent (or can't go on). */
const ARRIVED: readonly SquadStatus[] = ['arrived', 'holding', 'garrisoned', 'noRoute', 'routed'];

function sectorOf(place: Place, facts: TutorialFacts): number | undefined {
  return place.kind === 'sector' ? place.sector : facts.lastLost;
}

/** The map's sectors and where things are, for matching an order's place. */
export type Ground = { map: MapDef; sectors: Grid<number> };

/** Whether `command` is the order `match` asks for. A squad that holds a zone is moved with
 * `relocate` (it takes its zone along), the way the order's `approach` says. */
export function matches(match: OrderMatch, command: Command, facts: TutorialFacts | undefined, ground: Ground): boolean {
  const order = command.order;
  const inPlace = (place: Place | undefined, at: Vec2 | undefined): boolean => {
    if (place === undefined) return true;
    const want = facts && sectorOf(place, facts);
    return at !== undefined && want !== undefined && sectorAt(ground.sectors, ground.map.cellSize, at) === want;
  };
  switch (match.kind) {
    case 'deploy': {
      if (order.kind !== 'deploy' || order.unit !== match.unit) return false;
      if (match.building !== undefined) return order.to.kind === 'building' && order.to.building === match.building;
      return inPlace(match.in, placeCenter(order.to, facts, ground.map));
    }
    case 'build':
      if (order.kind !== 'build' || order.structure !== match.structure) return false;
      return inPlace(match.in, layoutStart(order.layout, ground.map));
    case 'wire':
    case 'blow':
      return order.kind === match.kind && order.bridge === match.bridge;
    case 'startAssault':
      return order.kind === 'startAssault';
    case 'useAbility':
      return order.kind === 'useAbility' && order.ability === match.ability && inPlace(match.in, aimedAt(order.target));
    case 'advance':
    case 'assault':
      return (order.kind === match.kind || (order.kind === 'relocate' && order.approach === match.kind)) && inPlace(match.in, order.to);
  }
}

/** Where an ability is aimed: its point, its line's start, or the spot a lift flies to. */
function aimedAt(target: Target): Vec2 {
  switch (target.kind) {
    case 'point':
      return target.at;
    case 'line':
      return target.from;
    case 'lift':
      return target.to;
  }
}

/** The middle of where a deploy goes: a new zone, a zone the player drew, or a building. */
function placeCenter(to: Extract<Order, { kind: 'deploy' }>['to'], facts: TutorialFacts | undefined, map: MapDef): Vec2 | undefined {
  switch (to.kind) {
    case 'point':
    case 'emplacement':
      return to.at;
    case 'newZone':
      return cellCenter(to.area.x, to.area.y, to.area.width, to.area.height, map);
    case 'zone': {
      const zone = facts?.zones.find((z) => z.ref.index === to.zone.index && z.ref.version === to.zone.version);
      return zone && cellCenter(zone.area.x, zone.area.y, zone.area.width, zone.area.height, map);
    }
    case 'building': {
      const area = map.destructibles[to.building]?.area;
      return area && cellCenter(area.x, area.y, area.width, area.height, map);
    }
  }
}

function cellCenter(x: number, y: number, width: number, height: number, map: MapDef): Vec2 {
  return { x: (x + width / 2) * map.cellSize, y: (y + height / 2) * map.cellSize };
}

/** Where a structure's layout starts (m): a piece's top-left cell, a line's first cell. */
function layoutStart(layout: Layout, map: MapDef): Vec2 {
  const at = layout.kind === 'piece' ? layout.at : layout.from;
  return cellCenter(at.x, at.y, 1, 1, map);
}
