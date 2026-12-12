// Decodes packed snapshots. The layout comes from sim.wasm (`snapshotLayout()`, sent in the
// worker's `ready` message); nothing here repeats it. Agents and fog are read through
// typed-array views without copying; the few hundred squads are decoded into objects.
//
// A snapshot is fog-filtered for its view: the viewer's own agents and the enemies it sees.
// An enemy squad has a record only while a member is visible, with status `routed` or
// `pinned` when it is (that's visible from across the field) and `unknown` otherwise. Zones
// are the viewer's own; structures its own, and the enemy's it sees (never a minefield).
// Territory is public: every view has every sector's holder and status, the momentum and the
// wave clock. So is the intel: the enemy commander's plan as its radio reports tell it. And
// so are the strikes: every ability in flight, from its cast, in every view (the telegraph).
// The Supplies, the abilities and the effects (reveals) are the viewer's own, and so is
// the wiring of each bridge. The objective's clock and outcome are public.
import { type AbilityView, decodeAbilitySections, type EffectView, type IncomingView, type StrikeView } from './abilitySections';
import type { Cell, CellArea, SnapshotLayout, SquadRef, StructureRef, Vec2, ZoneRef } from './protocol';
import { Side } from './side';

export { Side } from './side';
export { type AbilityView, type Availability, type EffectView, type IncomingView, type StrikeView } from './abilitySections';

/** Offsets in 4-byte words, relative to one agent record. */
export type AgentFields = {
  stride: number;
  prevX: number;
  prevY: number;
  x: number;
  y: number;
  style: number;
  /** Heading in bits 0–15, bearing (where its weapon points) in bits 16–31: read with `headingOf` and `bearingOf`. */
  facing: number;
};

/** Squad statuses, in the order of their codes in bits 24–31 of a squad's info. */
export const SQUAD_STATUSES = [
  'holding',
  'moving',
  'arrived',
  'noRoute',
  'inContact',
  'assaulting',
  'fallingBack',
  'routed',
  'garrisoned',
  'pinned',
  'building',
] as const;
/** The code of an enemy squad's status: its orders aren't known. */
export const UNKNOWN_STATUS = 0xff;
export type SquadStatus = (typeof SQUAD_STATUSES)[number] | 'unknown';

export function statusOf(code: number): SquadStatus {
  return code === UNKNOWN_STATUS ? 'unknown' : (SQUAD_STATUSES[code] ?? 'holding');
}

export function statusCode(status: SquadStatus): number {
  return status === 'unknown' ? UNKNOWN_STATUS : SQUAD_STATUSES.indexOf(status);
}

/** Whose picture a snapshot is: a side's, or everyone's (no fog). */
export type Viewer = Side | 'all';
const ALL_VIEWER = 255;

export type SquadView = {
  ref: SquadRef;
  side: Side;
  /** Index into the catalog's units. */
  unit: number;
  centroid: Vec2;
  status: SquadStatus;
  /** Where it was ordered to; its centroid while holding (and for an enemy squad). */
  target: Vec2;
  /** Living soldiers (for an enemy squad: the visible ones). */
  alive: number;
  /** Their mean suppression, 0–1. */
  suppression: number;
  /** 0–1; 0 for an enemy squad (its morale isn't known). */
  morale: number;
  /** The zone or building its order holds (none for an enemy squad). */
  post: SquadPost;
};

/** Where an own squad is posted: the zone (by its ref index) or the building (by its index
 * in map order) its order holds. */
export type SquadPost = { kind: 'none' } | { kind: 'zone'; index: number } | { kind: 'building'; building: number };

export const NO_POST: SquadPost = { kind: 'none' };

/** A squad's post, from its post word: kind bits 0–7 (0 none, 1 zone, 2 building), the index
 * bits 8–31. */
export function postOf(word: number): SquadPost {
  const index = word >>> 8;
  switch (word & 0xff) {
    case 1:
      return { kind: 'zone', index };
    case 2:
      return { kind: 'building', building: index };
    default:
      return NO_POST;
  }
}

/** A bridge or building, as the viewer knows it. */
export type DestructibleView = {
  destroyed: boolean;
  /** The side with soldiers inside, if the viewer knows of any. */
  holder: Side | undefined;
  /** Soldiers inside (of an enemy garrison: the ones the viewer sees). */
  seated: number;
  /** The viewer's wiring of a bridge, 0–1 (1: wired; 0 for a building or once down). */
  wiring: number;
};

/** A zone the viewer drew. */
export type ZoneView = {
  ref: ZoneRef;
  /** In cells. */
  area: CellArea;
  /** Squads ordered to hold it. */
  squads: number;
};

/** A structure the viewer knows of. */
export type StructureView = {
  ref: StructureRef;
  /** Index into the catalog's structures. */
  def: number;
  side: Side;
  /** The smallest rectangle around its cells. */
  area: CellArea;
  /** Mines left (0 for anything but a minefield). */
  charges: number;
  /** A fixed shape's piece (all of `area`), or a piece of a line: the run `first..=last` of
   * the cells of the whole line from `from` to `to` (`lineCells`). */
  shape: StructureShapeView;
  /** How many of its cells stand, in order: all, but fewer on a site engineers are building. */
  built: number;
  /** How far the work on a site's next cell has come, 0–1 (0 for the rest). */
  progress: number;
  /** The viewer's own standing asset (plan M15): ticks until it can fire again, and casts
   * left (none: unlimited). None for anything else. With several of the viewer's abilities
   * cast from it, the soonest ready and the most casts left. */
  asset: AssetView | undefined;
  /** Each of the viewer's abilities cast from it, as it stands for that one: each reloads
   * apart (plan M20). Empty for anything but the viewer's own standing asset. */
  uses: readonly AssetUseView[];
};

export type AssetView = { readyInTicks: number; ammo: number | undefined };

/** One of the viewer's abilities from one of its assets (plan M20): the catalog's ability,
 * ticks until it can be cast from there again, and casts left (none: unlimited). */
export type AssetUseView = { def: number; readyInTicks: number; ammo: number | undefined };

export type StructureShapeView = { kind: 'piece' } | { kind: 'line'; from: Cell; to: Cell; first: number; last: number };

/** A sector, as every view sees it (territory is public). */
export type SectorView = {
  holder: Side;
  /** 0–1: how far the other side is to taking it. */
  capture: number;
  /** Both sides have soldiers in it. */
  contested: boolean;
  /** Its holder can reach its own starting ground through sectors it holds. */
  supplied: boolean;
  /** A taken sector the attacker's waves may arrive at. */
  forward: boolean;
};

/** The attack's waves. */
export type WavesView = {
  arrived: number;
  total: number;
  /** Ticks to the next wave at the current momentum; undefined when none is coming (or in
   * prep, before the first). */
  nextInTicks: number | undefined;
};

/** The enemy commander's plan, as its radio reports tell it (the same in every view). A
 * gathering opposite `sector` at the staging point `at`, or the push going in from `from`. */
export type IntelView =
  | { kind: 'quiet' }
  | { kind: 'massing'; sector: number; at: Vec2; armor: boolean }
  | { kind: 'attacking'; sector: number; from: Vec2; reserve: 'held' | 'committed' };

export const QUIET: IntelView = { kind: 'quiet' };

/** One mark of the enemy commander's plan (plan M17), effort by effort: a massing at a
 * staging point, an attack going in from one, a group fixing a sector from its firing line,
 * vehicles bypassing toward a sector from a staging point, or a siege from its firing line. */
export type MarkView = {
  kind: 'massing' | 'attacking' | 'fixing' | 'bypassing' | 'sieging';
  sector: number;
  at: { x: number; y: number };
  armor: boolean;
  reserve: 'held' | 'committed';
};

const MARK_KINDS: readonly MarkView['kind'][] = ['massing', 'attacking', 'fixing', 'bypassing', 'sieging'];

/** The next-wave value of "none coming". */
const NO_WAVE = 0xffffffff;

/** Prep (buy and place a defense), the assault, or resolved (the battle is over and the
 * world stands still). */
/** An aircraft the viewer knows of (plan M18): its own side's, or an enemy one its side
 * tracks. `ref` names it across snapshots (to interpolate it). */
export type AircraftView = {
  ref: { index: number; version: number };
  side: Side;
  /** Index into the catalog's aircraft. */
  def: number;
  /** Its health over its kind's, 0–1. */
  health: number;
  at: Vec2;
  /** rad, 0 = +x. */
  heading: number;
  /** Ticks since it was shot down; none while it flies. */
  fallingTicks: number | undefined;
};

export type Phase = 'prep' | 'assault' | 'resolved';

/** Why a battle was won, in the order of the sim's `WinReason` codes. */
export const WIN_REASONS = ['held', 'attackSpent', 'bridgesDown'] as const;
/** Why a battle was lost, in the order of the sim's `LossReason` codes. */
export const LOSS_REASONS = ['sectorLost', 'forceGone', 'bridgesStanding', 'commandPost'] as const;

/** How the battle ended, from the header's objective word. */
export type OutcomeView =
  | { kind: 'won'; reason: (typeof WIN_REASONS)[number] }
  | { kind: 'lost'; reason: (typeof LOSS_REASONS)[number]; sector: number };

/** The header's clock value when no objective clock runs. */
const NO_CLOCK = 0xffffffff;
/** The wiring bits' full value: wired. */
const WIRED = 127;

/** How an agent's dot is drawn, as packed in bits 8–11 of its style. Derived by the sim. */
export const VISUALS = ['steady', 'suppressed', 'pinned', 'routing'] as const;
export type Visual = (typeof VISUALS)[number];

/** What the viewer buys with (all 0 for the `all` view): what's left (its budget, in prep),
 * and what it earned and spent in the assault. */
export type SuppliesView = { left: number; earned: number; spent: number };

export const NO_SUPPLIES: SuppliesView = { left: 0, earned: 0, spent: 0 };

/** A unit the player may buy in the assault (plan M24): its index in the catalog, the ticks
 * until it may be bought again (0: now), and how many squads of it stand. */
export type RecruitView = { unit: number; readyInTicks: number; standing: number };

/** One tick's view of the battlefield. `floats` and `words` share one buffer. */
export type Snapshot = {
  tick: number;
  agentCount: number;
  /** Agent records as floats: read positions with `floats[i * fields.stride + fields.x]`. */
  floats: Float32Array;
  /** The same records as u32: read styles with `words[i * fields.stride + fields.style]`. */
  words: Uint32Array;
  fields: AgentFields;
  squads: SquadView[];
  /** Per destructible, in map order. */
  destructibles: DestructibleView[];
  /** Per destructible, in map order: whether it's destroyed. */
  destroyed: boolean[];
  viewer: Viewer;
  phase: Phase;
  /** How the battle ended; undefined until it's resolved. */
  outcome: OutcomeView | undefined;
  /** Ticks left on the objective's clock; undefined without an objective, in prep, or once
   * resolved. */
  ticksLeft: number | undefined;
  supplies: SuppliesView;
  /** In the player's own view, in the mission's order. */
  recruits: RecruitView[];
  zones: ZoneView[];
  structures: StructureView[];
  /** Per sector, in map order. */
  sectors: SectorView[];
  /** The attacker's momentum, 0–1. */
  momentum: number;
  waves: WavesView;
  intel: IntelView;
  /** Every mark of the enemy commander's plan; `intel` is the first push's. */
  marks: MarkView[];
  abilities: AbilityView[];
  strikes: StrikeView[];
  effects: EffectView[];
  /** The impacts landing in the next 1.5 s, every strike's (`flights.ts` draws them). */
  incoming: IncomingView[];
  /** What flies that the viewer knows of, in the order it took off. */
  aircraft: AircraftView[];
  /** One bit per sight cell, row by row (bit `i % 32` of word `i / 32`): the viewer sees
   * it. Empty for the `all` view. */
  fog: Uint32Array;
};

/** Whether the viewer sees sight cell `(x, y)` of a grid `width` cells wide. */
export function fogVisible(fog: Uint32Array, width: number, x: number, y: number): boolean {
  const i = y * width + x;
  return ((fog[i >>> 5] ?? 0) & (1 << (i & 31))) !== 0;
}

export function sideOf(style: number): Side {
  return (style & 0xff) as Side;
}

/** The agent's squad, as the low 16 bits of its `SquadRef.index`. */
export function squadSlotOf(style: number): number {
  return style >>> 16;
}

export function visualOf(style: number): Visual {
  return VISUALS[(style >>> 8) & 0xf] ?? 'steady';
}

/** Whether the agent sits in a building. */
export function seatedOf(style: number): boolean {
  return ((style >>> 12) & 1) === 1;
}

/** Whether the agent's weapon is set up (a mortar): not at all, being set up, or set up. */
export type Mount = 'none' | 'settingUp' | 'setUp';
const MOUNTS: readonly Mount[] = ['none', 'settingUp', 'setUp'];

export function mountOf(style: number): Mount {
  return MOUNTS[(style >>> 13) & 0x3] ?? 'none';
}

const TURN = Math.PI * 2;

/** Where the agent faces, in radians (0–2π; 0 is +x, π/2 is +y), from its facing word. */
export function headingOf(facing: number): number {
  return ((facing & 0xffff) / 65536) * TURN;
}

/** Where the agent's weapon points, in radians: toward its target, else its heading. */
export function bearingOf(facing: number): number {
  return ((facing >>> 16) / 65536) * TURN;
}

/** The side code of "nobody" in a destructible's state. */
const NO_HOLDER = 255;

/** Whether two refs (of squads, zones or structures) name the same thing. */
export function sameRef(a: SquadRef | undefined, b: SquadRef | undefined): boolean {
  return a !== undefined && b !== undefined && a.index === b.index && a.version === b.version;
}

export const sameSquad = sameRef;

/** The zones the player sees and clicks: every zone in prep (the plan); from the assault
 * on, the zones some squad still holds. A zone whose squads were sent elsewhere or died
 * would only linger, empty. */
export function zonesShown(snapshot: Pick<Snapshot, 'phase' | 'zones'>): readonly ZoneView[] {
  return snapshot.phase === 'prep' ? snapshot.zones : snapshot.zones.filter((z) => z.squads > 0);
}

const WORD = 4;

/** Phases, in the order of their header codes. */
const PHASES: readonly Phase[] = ['prep', 'assault', 'resolved'];

/** The objective word: outcome bits 0–7 (0 none, 1 won, 2 lost), reason 8–15, the lost
 * sector 16–31. */
export function outcomeOf(word: number): OutcomeView | undefined {
  const reason = (word >>> 8) & 0xff;
  switch (word & 0xff) {
    case 1: {
      const won = WIN_REASONS[reason];
      return won && { kind: 'won', reason: won };
    }
    case 2: {
      const lost = LOSS_REASONS[reason];
      return lost && { kind: 'lost', reason: lost, sector: word >>> 16 };
    }
    default:
      return undefined;
  }
}

export function decodeSnapshot(buffer: ArrayBuffer, layout: SnapshotLayout): Snapshot {
  const { header, agent, squad, destructible, zone, structure, sector, ability, strike, effect, fog } = layout;
  if (buffer.byteLength < header.bytes) throw new Error(`snapshot too short: ${buffer.byteLength} bytes`);
  const view = new DataView(buffer);
  const word = (at: number) => view.getUint32(at, true);
  const float = (at: number) => view.getFloat32(at, true);

  const version = word(header.version);
  if (version !== layout.version) {
    throw new Error(`snapshot version ${version}, but the layout is version ${layout.version}; rebuild sim.wasm`);
  }
  const tick = word(header.tick);
  const agentCount = word(header.agentCount);
  const squadCount = word(header.squadCount);
  const destructibleCount = word(header.destructibleCount);
  const viewerCode = word(header.viewer);
  const fogWords = word(header.fogWords);
  const zoneCount = word(header.zoneCount);
  const structureCount = word(header.structureCount);
  const sectorCount = word(header.sectorCount);
  const abilityCount = word(header.abilityCount);
  const strikeCount = word(header.strikeCount);
  const effectCount = word(header.effectCount);
  const incomingCount = word(header.incomingCount);
  const markCount = word(header.markCount);
  const aircraftCount = word(header.aircraftCount);
  const assetCount = word(header.assetCount);
  const recruitCount = word(header.recruitCount);

  const squadsAt = header.bytes + agentCount * agent.stride;
  const destructiblesAt = squadsAt + squadCount * squad.stride;
  const zonesAt = destructiblesAt + destructibleCount * destructible.stride;
  const structuresAt = zonesAt + zoneCount * zone.stride;
  const sectorsAt = structuresAt + structureCount * structure.stride;
  const abilitiesAt = sectorsAt + sectorCount * sector.stride;
  const strikesAt = abilitiesAt + abilityCount * ability.stride;
  const effectsAt = strikesAt + strikeCount * strike.stride;
  const incomingAt = effectsAt + effectCount * effect.stride;
  const marksAt = incomingAt + incomingCount * layout.incoming.stride;
  const aircraftAt = marksAt + markCount * layout.mark.stride;
  const assetsAt = aircraftAt + aircraftCount * layout.aircraft.stride;
  const recruitsAt = assetsAt + assetCount * layout.asset.stride;
  const fogAt = recruitsAt + recruitCount * layout.recruit.stride;
  const expected = fogAt + fogWords * fog.stride;
  if (buffer.byteLength !== expected) {
    throw new Error(
      `snapshot is ${buffer.byteLength} bytes, expected ${expected} for ${agentCount} agents, ` +
        `${squadCount} squads, ${destructibleCount} destructibles, ${zoneCount} zones, ` +
        `${structureCount} structures, ${sectorCount} sectors, ${abilityCount} abilities, ` +
        `${strikeCount} strikes, ${effectCount} effects, ${incomingCount} incoming, ${markCount} marks, ` +
        `${aircraftCount} aircraft, ${assetCount} assets, ${recruitCount} recruits and ${fogWords} fog words`,
    );
  }
  const area = (at: number, origin: number, size: number): CellArea => {
    const o = word(at + origin);
    const s = word(at + size);
    return { x: o & 0xffff, y: o >>> 16, width: s & 0xffff, height: s >>> 16 };
  };

  const squads: SquadView[] = [];
  for (let i = 0; i < squadCount; i++) {
    const at = squadsAt + i * squad.stride;
    const info = word(at + squad.info);
    const strength = word(at + squad.strength);
    squads.push({
      ref: { index: word(at + squad.index), version: word(at + squad.version) },
      unit: info & 0xffff,
      side: ((info >>> 16) & 0xff) as Side,
      status: statusOf(info >>> 24),
      centroid: { x: float(at + squad.centroidX), y: float(at + squad.centroidY) },
      target: { x: float(at + squad.targetX), y: float(at + squad.targetY) },
      alive: strength & 0xffff,
      suppression: ((strength >>> 16) & 0xff) / 255,
      morale: ((strength >>> 24) & 0xff) / 255,
      post: postOf(word(at + squad.post)),
    });
  }
  const destructibles: DestructibleView[] = [];
  for (let i = 0; i < destructibleCount; i++) {
    const state = word(destructiblesAt + i * destructible.stride + destructible.state);
    const holder = (state >>> 8) & 0xff;
    destructibles.push({
      destroyed: (state & 1) === 1,
      holder: holder === NO_HOLDER ? undefined : (holder as Side),
      seated: state >>> 16,
      wiring: ((state >>> 1) & 0x7f) / WIRED,
    });
  }

  const zones: ZoneView[] = [];
  for (let i = 0; i < zoneCount; i++) {
    const at = zonesAt + i * zone.stride;
    zones.push({
      ref: { index: word(at + zone.index), version: word(at + zone.version) },
      area: area(at, zone.origin, zone.size),
      squads: word(at + zone.squads),
    });
  }
  const uses: AssetUseView[][] = Array.from({ length: structureCount }, () => []);
  for (let i = 0; i < assetCount; i++) {
    const at = assetsAt + i * layout.asset.stride;
    const ammo = word(at + layout.asset.ammo);
    uses[word(at + layout.asset.structure)]?.push({
      def: word(at + layout.asset.def),
      readyInTicks: word(at + layout.asset.ready),
      ammo: ammo === 0xffffffff ? undefined : ammo,
    });
  }
  const structures: StructureView[] = [];
  for (let i = 0; i < structureCount; i++) {
    const at = structuresAt + i * structure.stride;
    const info = word(at + structure.info);
    structures.push({
      ref: { index: word(at + structure.index), version: word(at + structure.version) },
      def: info & 0xffff,
      side: ((info >>> 16) & 0xff) as Side,
      area: area(at, structure.origin, structure.size),
      charges: word(at + structure.charges),
      shape: structureShape(word(at + structure.from), word(at + structure.to), word(at + structure.span)),
      built: word(at + structure.built),
      progress: word(at + structure.progress) / 65_535,
      asset: assetOf(word(at + structure.asset)),
      uses: uses[i] ?? [],
    });
  }

  const sectors: SectorView[] = [];
  for (let i = 0; i < sectorCount; i++) {
    const state = word(sectorsAt + i * sector.stride + sector.state);
    sectors.push({
      holder: (state & 0xff) as Side,
      capture: ((state >>> 8) & 0xff) / 255,
      contested: ((state >>> 16) & 1) === 1,
      supplied: ((state >>> 17) & 1) === 1,
      forward: ((state >>> 18) & 1) === 1,
    });
  }
  const { abilities, strikes, effects, incoming } = decodeAbilitySections(view, layout, abilitiesAt, {
    abilities: abilityCount,
    strikes: strikeCount,
    effects: effectCount,
    incoming: incomingCount,
  });
  const nextWave = word(header.nextWave);
  const intelWord = word(header.intel);
  const intelAt = { x: float(header.intelX), y: float(header.intelY) };
  const intelSector = (intelWord >>> 8) & 0xffff;
  const intel: IntelView =
    (intelWord & 0xff) === 1
      ? { kind: 'massing', sector: intelSector, at: intelAt, armor: ((intelWord >>> 24) & 1) === 1 }
      : (intelWord & 0xff) === 2
        ? { kind: 'attacking', sector: intelSector, from: intelAt, reserve: ((intelWord >>> 25) & 1) === 1 ? 'committed' : 'held' }
        : QUIET;

  const marks: MarkView[] = [];
  for (let i = 0; i < markCount; i++) {
    const at = marksAt + i * layout.mark.stride;
    const info = word(at + layout.mark.info);
    const kind = MARK_KINDS[(info & 0xff) - 1];
    if (!kind) continue;
    marks.push({
      kind,
      sector: (info >>> 8) & 0xffff,
      at: { x: float(at + layout.mark.x), y: float(at + layout.mark.y) },
      armor: ((info >>> 24) & 1) === 1,
      reserve: ((info >>> 25) & 1) === 1 ? 'committed' : 'held',
    });
  }

  const aircraft: AircraftView[] = [];
  for (let i = 0; i < aircraftCount; i++) {
    const at = aircraftAt + i * layout.aircraft.stride;
    const info = word(at + layout.aircraft.info);
    const fall = word(at + layout.aircraft.fall);
    aircraft.push({
      ref: { index: word(at + layout.aircraft.index), version: word(at + layout.aircraft.version) },
      side: (info & 0xff) as Side,
      def: (info >>> 8) & 0xffff,
      health: (info >>> 24) / 255,
      at: { x: float(at + layout.aircraft.x), y: float(at + layout.aircraft.y) },
      heading: float(at + layout.aircraft.heading),
      fallingTicks: fall === 0 ? undefined : fall - 1,
    });
  }

  const recruits: RecruitView[] = [];
  for (let i = 0; i < recruitCount; i++) {
    const at = recruitsAt + i * layout.recruit.stride;
    recruits.push({
      unit: word(at + layout.recruit.unit),
      readyInTicks: word(at + layout.recruit.ready),
      standing: word(at + layout.recruit.standing),
    });
  }

  const ticksLeft = word(header.ticksLeft);
  const agentWords = (agentCount * agent.stride) / WORD;
  return {
    tick,
    agentCount,
    floats: new Float32Array(buffer, header.bytes, agentWords),
    words: new Uint32Array(buffer, header.bytes, agentWords),
    fields: {
      stride: agent.stride / WORD,
      prevX: agent.prevX / WORD,
      prevY: agent.prevY / WORD,
      x: agent.x / WORD,
      y: agent.y / WORD,
      style: agent.style / WORD,
      facing: agent.facing / WORD,
    },
    squads,
    destructibles,
    destroyed: destructibles.map((d) => d.destroyed),
    viewer: viewerCode === ALL_VIEWER ? 'all' : (viewerCode as Side),
    phase: PHASES[word(header.phase)] ?? 'assault',
    outcome: outcomeOf(word(header.objective)),
    ticksLeft: ticksLeft === NO_CLOCK ? undefined : ticksLeft,
    supplies: { left: word(header.supplies), earned: word(header.suppliesEarned), spent: word(header.suppliesSpent) },
    recruits,
    zones,
    structures,
    sectors,
    momentum: word(header.momentum) / 255,
    waves: {
      arrived: word(header.wavesArrived),
      total: word(header.wavesTotal),
      nextInTicks: nextWave === NO_WAVE ? undefined : nextWave,
    },
    intel,
    marks,
    abilities,
    strikes,
    effects,
    incoming,
    aircraft,
    fog: new Uint32Array(buffer, fogAt, fogWords),
  };
}

/** A structure record's line words (`x | y << 16` ends, `first | last << 16` run). A line is
 * at least 2 cells long, so a fixed shape's zeros never read as one. */
function structureShape(from: number, to: number, span: number): StructureShapeView {
  if (from === to) return { kind: 'piece' };
  const cell = (w: number): Cell => ({ x: w & 0xffff, y: w >>> 16 });
  return { kind: 'line', from: cell(from), to: cell(to), first: span & 0xffff, last: span >>> 16 };
}

/** A structure's asset word: none unless bit 24 is set. */
function assetOf(w: number): AssetView | undefined {
  if (!(w & (1 << 24))) return undefined;
  const ammo = (w >>> 16) & 0xff;
  return { readyInTicks: w & 0xffff, ammo: ammo === 0xff ? undefined : ammo };
}
