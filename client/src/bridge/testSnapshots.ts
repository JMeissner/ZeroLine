// Test helpers: build packed snapshots by hand. Production code gets its layout from
// sim.wasm; tests use this copy of it (pinned on the Rust side by a golden-bytes test).
import type { CellArea, SnapshotLayout, SquadRef } from './protocol';
import {
  type AbilityView,
  type AircraftView,
  type DestructibleView,
  type EffectView,
  decodeSnapshot,
  type IncomingView,
  type MarkView,
  type IntelView,
  LOSS_REASONS,
  type OutcomeView,
  type Phase,
  type SectorView,
  type Side,
  type Snapshot,
  type SquadStatus,
  type StrikeView,
  type StructureView,
  statusCode,
  VISUALS,
  type Viewer,
  type Visual,
  type WavesView,
  WIN_REASONS,
  NO_POST,
  NO_SUPPLIES,
  type RecruitView,
  type SuppliesView,
  type SquadPost,
  type ZoneView,
} from './snapshot';

/** An ability for a test snapshot: ready and without assets unless said. */
export type TestAbility = Pick<AbilityView, 'def' | 'readyInTicks'> & Partial<AbilityView>;
/** A strike for a test snapshot: from overhead unless it has an origin. */
export type TestStrike = Omit<StrikeView, 'origin'> & { origin?: StrikeView['origin'] };
/** A structure for a test snapshot: no asset (and no ability's use of it) unless it has one. */
export type TestStructure = Omit<StructureView, 'asset' | 'uses'> & { asset?: StructureView['asset']; uses?: StructureView['uses'] };

export const TEST_LAYOUT: SnapshotLayout = {
  version: 17,
  header: {
    bytes: 124,
    version: 0,
    tick: 4,
    agentCount: 8,
    squadCount: 12,
    destructibleCount: 16,
    viewer: 20,
    fogWords: 24,
    phase: 28,
    supplies: 32,
    zoneCount: 36,
    structureCount: 40,
    sectorCount: 44,
    momentum: 48,
    wavesArrived: 52,
    wavesTotal: 56,
    nextWave: 60,
    intel: 64,
    intelX: 68,
    intelY: 72,
    suppliesEarned: 76,
    abilityCount: 80,
    strikeCount: 84,
    effectCount: 88,
    objective: 92,
    ticksLeft: 96,
    incomingCount: 100,
    markCount: 104,
    aircraftCount: 108,
    assetCount: 112,
    suppliesSpent: 116,
    recruitCount: 120,
  },
  agent: { stride: 24, prevX: 0, prevY: 4, x: 8, y: 12, style: 16, facing: 20 },
  squad: {
    stride: 36,
    index: 0,
    version: 4,
    info: 8,
    strength: 12,
    centroidX: 16,
    centroidY: 20,
    targetX: 24,
    targetY: 28,
    post: 32,
  },
  destructible: { stride: 4, state: 0 },
  zone: { stride: 20, index: 0, version: 4, origin: 8, size: 12, squads: 16 },
  structure: { stride: 48, index: 0, version: 4, info: 8, origin: 12, size: 16, charges: 20, from: 24, to: 28, span: 32, built: 36, progress: 40, asset: 44 },
  sector: { stride: 4, state: 0 },
  ability: { stride: 16, def: 0, ready: 4, availability: 8, ammo: 12 },
  strike: { stride: 36, info: 0, fromX: 4, fromY: 8, toX: 12, toY: 16, first: 20, end: 24, originX: 28, originY: 32 },
  effect: { stride: 20, info: 0, x: 4, y: 8, radius: 12, end: 16 },
  incoming: { stride: 16, strike: 0, x: 4, y: 8, ticks: 12 },
  mark: { stride: 12, info: 0, x: 4, y: 8 },
  aircraft: { stride: 28, index: 0, version: 4, info: 8, x: 12, y: 16, heading: 20, fall: 24 },
  asset: { stride: 16, structure: 0, def: 4, ready: 8, ammo: 12 },
  recruit: { stride: 12, unit: 0, ready: 4, standing: 8 },
  fog: { stride: 4 },
};

export type TestAgent = {
  prev: [number, number];
  pos: [number, number];
  side: Side;
  squadSlot?: number;
  /** Default `steady`. */
  visual?: Visual;
  seated?: boolean;
  /** Radians, default 0. */
  heading?: number;
  /** Radians, default the heading. */
  bearing?: number;
};

export type TestSquad = {
  ref: SquadRef;
  side: Side;
  unit: number;
  status: SquadStatus;
  centroid: [number, number];
  /** Defaults to the centroid. */
  target?: [number, number];
  /** Default 1. */
  alive?: number;
  /** 0–1, default 0. */
  suppression?: number;
  /** 0–1, default 1. */
  morale?: number;
  /** Default none. */
  post?: SquadPost;
};

export type TestWorld = {
  agents?: TestAgent[];
  squads?: TestSquad[];
  /** Shorthand for destructibles nobody holds. */
  destroyed?: boolean[];
  /** Overrides `destroyed`. */
  destructibles?: DestructibleView[];
  /** Default `all`, with no fog words. */
  viewer?: Viewer;
  fog?: number[];
  /** Default `assault`. */
  phase?: Phase;
  /** Default none. */
  supplies?: Partial<SuppliesView>;
  /** Default none. */
  recruits?: RecruitView[];
  zones?: ZoneView[];
  structures?: TestStructure[];
  sectors?: SectorView[];
  /** 0–1, default 0. */
  momentum?: number;
  /** Default none: 0 of 0, none coming. */
  waves?: WavesView;
  /** Default quiet. */
  intel?: IntelView;
  /** Default none. */
  outcome?: OutcomeView;
  /** Default none (no clock running). */
  ticksLeft?: number;
  abilities?: TestAbility[];
  strikes?: TestStrike[];
  effects?: EffectView[];
  incoming?: IncomingView[];
  marks?: MarkView[];
  aircraft?: AircraftView[];
};

export function packSnapshot(tick: number, world: TestWorld, layout = TEST_LAYOUT): ArrayBuffer {
  const { agents = [], squads = [], viewer = 'all', fog = [], phase = 'assault', recruits = [] } = world;
  const { zones = [], structures = [], sectors = [], momentum = 0 } = world;
  const { abilities = [], strikes = [], effects = [], incoming = [], marks = [], aircraft = [] } = world;
  const supplies = { ...NO_SUPPLIES, ...world.supplies };
  const waves = world.waves ?? { arrived: 0, total: 0, nextInTicks: undefined };
  const destroyed: DestructibleView[] =
    world.destructibles ?? (world.destroyed ?? []).map((d) => ({ destroyed: d, holder: undefined, seated: 0, wiring: 0 }));
  const { header, agent, squad, destructible, zone, structure, sector, ability, strike, effect } = layout;
  const incomingLayout = layout.incoming;
  const squadsAt = header.bytes + agents.length * agent.stride;
  const destructiblesAt = squadsAt + squads.length * squad.stride;
  const zonesAt = destructiblesAt + destroyed.length * destructible.stride;
  const structuresAt = zonesAt + zones.length * zone.stride;
  const sectorsAt = structuresAt + structures.length * structure.stride;
  const abilitiesAt = sectorsAt + sectors.length * sector.stride;
  const strikesAt = abilitiesAt + abilities.length * ability.stride;
  const effectsAt = strikesAt + strikes.length * strike.stride;
  const incomingAt = effectsAt + effects.length * effect.stride;
  const marksAt = incomingAt + incoming.length * incomingLayout.stride;
  const aircraftAt = marksAt + marks.length * layout.mark.stride;
  const assetUses = structures.flatMap((s, i) => (s.uses ?? []).map((u) => ({ structure: i, ...u })));
  const assetsAt = aircraftAt + aircraft.length * layout.aircraft.stride;
  const recruitsAt = assetsAt + assetUses.length * layout.asset.stride;
  const fogAt = recruitsAt + recruits.length * layout.recruit.stride;
  const buffer = new ArrayBuffer(fogAt + fog.length * layout.fog.stride);
  const view = new DataView(buffer);
  view.setUint32(header.version, layout.version, true);
  view.setUint32(header.tick, tick, true);
  view.setUint32(header.agentCount, agents.length, true);
  view.setUint32(header.squadCount, squads.length, true);
  view.setUint32(header.destructibleCount, destroyed.length, true);
  view.setUint32(header.viewer, viewer === 'all' ? 255 : viewer, true);
  view.setUint32(header.fogWords, fog.length, true);
  view.setUint32(header.phase, ['prep', 'assault', 'resolved'].indexOf(phase), true);
  view.setUint32(header.objective, objectiveWord(world.outcome), true);
  view.setUint32(header.ticksLeft, world.ticksLeft ?? 0xffffffff, true);
  view.setUint32(header.supplies, supplies.left, true);
  view.setUint32(header.suppliesEarned, supplies.earned, true);
  view.setUint32(header.suppliesSpent, supplies.spent, true);
  view.setUint32(header.recruitCount, recruits.length, true);
  recruits.forEach((r, i) => {
    const at = recruitsAt + i * layout.recruit.stride;
    view.setUint32(at + layout.recruit.unit, r.unit, true);
    view.setUint32(at + layout.recruit.ready, r.readyInTicks, true);
    view.setUint32(at + layout.recruit.standing, r.standing, true);
  });
  view.setUint32(header.zoneCount, zones.length, true);
  view.setUint32(header.structureCount, structures.length, true);
  view.setUint32(header.sectorCount, sectors.length, true);
  view.setUint32(header.momentum, Math.round(momentum * 255), true);
  view.setUint32(header.wavesArrived, waves.arrived, true);
  view.setUint32(header.wavesTotal, waves.total, true);
  view.setUint32(header.nextWave, waves.nextInTicks ?? 0xffffffff, true);
  const intel = world.intel ?? { kind: 'quiet' };
  const [kind, intelSector, flags, point] =
    intel.kind === 'massing'
      ? [1, intel.sector, intel.armor ? 1 << 24 : 0, intel.at]
      : intel.kind === 'attacking'
        ? [2, intel.sector, intel.reserve === 'committed' ? 1 << 25 : 0, intel.from]
        : [0, 0, 0, { x: 0, y: 0 }];
  view.setUint32(header.intel, (kind | (intelSector << 8) | flags) >>> 0, true);
  view.setFloat32(header.intelX, point.x, true);
  view.setFloat32(header.intelY, point.y, true);
  view.setUint32(header.abilityCount, abilities.length, true);
  view.setUint32(header.strikeCount, strikes.length, true);
  view.setUint32(header.effectCount, effects.length, true);
  view.setUint32(header.incomingCount, incoming.length, true);
  view.setUint32(header.markCount, marks.length, true);
  view.setUint32(header.aircraftCount, aircraft.length, true);
  view.setUint32(header.assetCount, assetUses.length, true);
  assetUses.forEach((u, i) => {
    const at = assetsAt + i * layout.asset.stride;
    view.setUint32(at + layout.asset.structure, u.structure, true);
    view.setUint32(at + layout.asset.def, u.def, true);
    view.setUint32(at + layout.asset.ready, u.readyInTicks, true);
    view.setUint32(at + layout.asset.ammo, u.ammo ?? 0xffffffff, true);
  });
  aircraft.forEach((a, i) => {
    const at = aircraftAt + i * layout.aircraft.stride;
    view.setUint32(at + layout.aircraft.index, a.ref.index, true);
    view.setUint32(at + layout.aircraft.version, a.ref.version, true);
    view.setUint32(at + layout.aircraft.info, (a.side | (a.def << 8) | (Math.round(a.health * 255) << 24)) >>> 0, true);
    view.setFloat32(at + layout.aircraft.x, a.at.x, true);
    view.setFloat32(at + layout.aircraft.y, a.at.y, true);
    view.setFloat32(at + layout.aircraft.heading, a.heading, true);
    view.setUint32(at + layout.aircraft.fall, a.fallingTicks === undefined ? 0 : a.fallingTicks + 1, true);
  });
  marks.forEach((m, i) => {
    const at = marksAt + i * layout.mark.stride;
    const code = ['massing', 'attacking', 'fixing', 'bypassing', 'sieging'].indexOf(m.kind) + 1;
    const flags = (m.armor ? 1 << 24 : 0) | (m.reserve === 'committed' ? 1 << 25 : 0);
    view.setUint32(at + layout.mark.info, (code | (m.sector << 8) | flags) >>> 0, true);
    view.setFloat32(at + layout.mark.x, m.at.x, true);
    view.setFloat32(at + layout.mark.y, m.at.y, true);
  });
  abilities.forEach((a, i) => {
    const at = abilitiesAt + i * ability.stride;
    view.setUint32(at + ability.def, a.def, true);
    view.setUint32(at + ability.ready, a.readyInTicks, true);
    const code = ['ready', 'reloading', 'empty', 'noAsset'].indexOf(a.availability ?? 'ready');
    view.setUint32(at + ability.availability, (code | ((a.assetsReady ?? 0) << 8) | ((a.assets ?? 0) << 16)) >>> 0, true);
    view.setUint32(at + ability.ammo, a.ammo ?? 0xffffffff, true);
  });
  strikes.forEach((s, i) => {
    const at = strikesAt + i * strike.stride;
    view.setUint32(at + strike.info, (s.side | (s.def << 8) | (s.origin ? 1 << 24 : 0)) >>> 0, true);
    view.setFloat32(at + strike.originX, s.origin?.x ?? s.from.x, true);
    view.setFloat32(at + strike.originY, s.origin?.y ?? s.from.y, true);
    view.setFloat32(at + strike.fromX, s.from.x, true);
    view.setFloat32(at + strike.fromY, s.from.y, true);
    view.setFloat32(at + strike.toX, s.to.x, true);
    view.setFloat32(at + strike.toY, s.to.y, true);
    view.setUint32(at + strike.first, s.firstInTicks, true);
    view.setUint32(at + strike.end, s.endInTicks, true);
  });
  effects.forEach((e, i) => {
    const at = effectsAt + i * effect.stride;
    view.setUint32(at + effect.info, ((e.kind === 'sweep' ? 2 : 1) | (e.side << 8)) >>> 0, true);
    view.setFloat32(at + effect.x, e.at.x, true);
    view.setFloat32(at + effect.y, e.at.y, true);
    view.setFloat32(at + effect.radius, e.radius, true);
    view.setUint32(at + effect.end, e.endInTicks, true);
  });
  incoming.forEach((n, i) => {
    const at = incomingAt + i * incomingLayout.stride;
    view.setUint32(at + incomingLayout.strike, n.strike, true);
    view.setFloat32(at + incomingLayout.x, n.at.x, true);
    view.setFloat32(at + incomingLayout.y, n.at.y, true);
    view.setUint32(at + incomingLayout.ticks, n.inTicks, true);
  });
  const area = (at: number, origin: number, size: number, a: CellArea) => {
    view.setUint32(at + origin, (a.x | (a.y << 16)) >>> 0, true);
    view.setUint32(at + size, (a.width | (a.height << 16)) >>> 0, true);
  };
  agents.forEach((a, i) => {
    const at = header.bytes + i * agent.stride;
    view.setFloat32(at + agent.prevX, a.prev[0], true);
    view.setFloat32(at + agent.prevY, a.prev[1], true);
    view.setFloat32(at + agent.x, a.pos[0], true);
    view.setFloat32(at + agent.y, a.pos[1], true);
    const visual = VISUALS.indexOf(a.visual ?? 'steady');
    const style = a.side | (visual << 8) | ((a.seated ? 1 : 0) << 12) | ((a.squadSlot ?? 0) << 16);
    view.setUint32(at + agent.style, style >>> 0, true);
    const heading = a.heading ?? 0;
    view.setUint32(at + agent.facing, (angleWord(heading) | (angleWord(a.bearing ?? heading) << 16)) >>> 0, true);
  });
  squads.forEach((s, i) => {
    const at = squadsAt + i * squad.stride;
    const target = s.target ?? s.centroid;
    const info = (s.unit | (s.side << 16) | (statusCode(s.status) << 24)) >>> 0;
    const morale = Math.round((s.morale ?? 1) * 255);
    const strength = ((s.alive ?? 1) | (Math.round((s.suppression ?? 0) * 255) << 16) | (morale << 24)) >>> 0;
    view.setUint32(at + squad.index, s.ref.index, true);
    view.setUint32(at + squad.version, s.ref.version, true);
    view.setUint32(at + squad.info, info, true);
    view.setUint32(at + squad.strength, strength, true);
    view.setFloat32(at + squad.centroidX, s.centroid[0], true);
    view.setFloat32(at + squad.centroidY, s.centroid[1], true);
    view.setFloat32(at + squad.targetX, target[0], true);
    view.setFloat32(at + squad.targetY, target[1], true);
    view.setUint32(at + squad.post, postWord(s.post ?? NO_POST), true);
  });
  destroyed.forEach((d, i) => {
    const wiring = Math.round(d.wiring * 127) << 1;
    const state = (d.destroyed ? 1 : 0) | wiring | ((d.holder ?? 255) << 8) | (d.seated << 16);
    view.setUint32(destructiblesAt + i * destructible.stride, state >>> 0, true);
  });
  zones.forEach((z, i) => {
    const at = zonesAt + i * zone.stride;
    view.setUint32(at + zone.index, z.ref.index, true);
    view.setUint32(at + zone.version, z.ref.version, true);
    area(at, zone.origin, zone.size, z.area);
    view.setUint32(at + zone.squads, z.squads, true);
  });
  structures.forEach((s, i) => {
    const at = structuresAt + i * structure.stride;
    view.setUint32(at + structure.index, s.ref.index, true);
    view.setUint32(at + structure.version, s.ref.version, true);
    view.setUint32(at + structure.info, (s.def | (s.side << 16)) >>> 0, true);
    area(at, structure.origin, structure.size, s.area);
    view.setUint32(at + structure.charges, s.charges, true);
    view.setUint32(at + structure.built, s.built, true);
    view.setUint32(at + structure.progress, Math.round(s.progress * 65_535), true);
    if (s.asset) {
      const ammo = s.asset.ammo === undefined ? 0xff : Math.min(s.asset.ammo, 0xfe);
      view.setUint32(at + structure.asset, (Math.min(s.asset.readyInTicks, 0xffff) | (ammo << 16) | (1 << 24)) >>> 0, true);
    }
    if (s.shape.kind === 'line') {
      const cell = (c: { x: number; y: number }) => (c.x | (c.y << 16)) >>> 0;
      view.setUint32(at + structure.from, cell(s.shape.from), true);
      view.setUint32(at + structure.to, cell(s.shape.to), true);
      view.setUint32(at + structure.span, (s.shape.first | (s.shape.last << 16)) >>> 0, true);
    }
  });
  sectors.forEach((s, i) => {
    const state =
      s.holder |
      (Math.round(s.capture * 255) << 8) |
      ((s.contested ? 1 : 0) << 16) |
      ((s.supplied ? 1 : 0) << 17) |
      ((s.forward ? 1 : 0) << 18);
    view.setUint32(sectorsAt + i * sector.stride + sector.state, state >>> 0, true);
  });
  fog.forEach((w, i) => view.setUint32(fogAt + i * layout.fog.stride, w >>> 0, true));
  return buffer;
}

/** An angle as a fraction of a full turn × 65536 (as the sim packs it). */
function angleWord(radians: number): number {
  const turn = Math.PI * 2;
  const wrapped = ((radians % turn) + turn) % turn;
  return Math.round((wrapped / turn) * 65536) & 0xffff;
}

/** The header's objective word for an outcome. */
function objectiveWord(outcome: OutcomeView | undefined): number {
  if (!outcome) return 0;
  if (outcome.kind === 'won') return (1 | (WIN_REASONS.indexOf(outcome.reason) << 8)) >>> 0;
  return (2 | (LOSS_REASONS.indexOf(outcome.reason) << 8) | (outcome.sector << 16)) >>> 0;
}

/** A decoded snapshot: from a world, or (shorthand) just agents. */
export function testSnapshot(tick: number, world: TestWorld | TestAgent[] = {}): Snapshot {
  return decodeSnapshot(packSnapshot(tick, Array.isArray(world) ? { agents: world } : world), TEST_LAYOUT);
}

/** A post's word, as the sim packs it. */
function postWord(post: SquadPost): number {
  switch (post.kind) {
    case 'none':
      return 0;
    case 'zone':
      return (1 | (post.index << 8)) >>> 0;
    case 'building':
      return (2 | (post.building << 8)) >>> 0;
  }
}
