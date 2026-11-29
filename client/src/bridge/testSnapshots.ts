// Test helpers: build packed snapshots by hand. Production code gets its layout from
// sim.wasm; tests use this copy of it (pinned on the Rust side by a golden-bytes test).
import type { SnapshotLayout, SquadRef } from './protocol';
import {
  type DestructibleView,
  decodeSnapshot,
  type Side,
  type Snapshot,
  type SquadStatus,
  statusCode,
  VISUALS,
  type Viewer,
  type Visual,
} from './snapshot';

export const TEST_LAYOUT: SnapshotLayout = {
  version: 4,
  header: { bytes: 28, version: 0, tick: 4, agentCount: 8, squadCount: 12, destructibleCount: 16, viewer: 20, fogWords: 24 },
  agent: { stride: 20, prevX: 0, prevY: 4, x: 8, y: 12, style: 16 },
  squad: {
    stride: 32,
    index: 0,
    version: 4,
    info: 8,
    strength: 12,
    centroidX: 16,
    centroidY: 20,
    targetX: 24,
    targetY: 28,
  },
  destructible: { stride: 4, state: 0 },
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
};

export function packSnapshot(tick: number, world: TestWorld, layout = TEST_LAYOUT): ArrayBuffer {
  const { agents = [], squads = [], viewer = 'all', fog = [] } = world;
  const destroyed: DestructibleView[] =
    world.destructibles ?? (world.destroyed ?? []).map((d) => ({ destroyed: d, holder: undefined, seated: 0 }));
  const { header, agent, squad, destructible } = layout;
  const squadsAt = header.bytes + agents.length * agent.stride;
  const destructiblesAt = squadsAt + squads.length * squad.stride;
  const fogAt = destructiblesAt + destroyed.length * destructible.stride;
  const buffer = new ArrayBuffer(fogAt + fog.length * layout.fog.stride);
  const view = new DataView(buffer);
  view.setUint32(header.version, layout.version, true);
  view.setUint32(header.tick, tick, true);
  view.setUint32(header.agentCount, agents.length, true);
  view.setUint32(header.squadCount, squads.length, true);
  view.setUint32(header.destructibleCount, destroyed.length, true);
  view.setUint32(header.viewer, viewer === 'all' ? 255 : viewer, true);
  view.setUint32(header.fogWords, fog.length, true);
  agents.forEach((a, i) => {
    const at = header.bytes + i * agent.stride;
    view.setFloat32(at + agent.prevX, a.prev[0], true);
    view.setFloat32(at + agent.prevY, a.prev[1], true);
    view.setFloat32(at + agent.x, a.pos[0], true);
    view.setFloat32(at + agent.y, a.pos[1], true);
    const visual = VISUALS.indexOf(a.visual ?? 'steady');
    const style = a.side | (visual << 8) | ((a.seated ? 1 : 0) << 12) | ((a.squadSlot ?? 0) << 16);
    view.setUint32(at + agent.style, style >>> 0, true);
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
  });
  destroyed.forEach((d, i) => {
    const state = (d.destroyed ? 1 : 0) | ((d.holder ?? 255) << 8) | (d.seated << 16);
    view.setUint32(destructiblesAt + i * destructible.stride, state >>> 0, true);
  });
  fog.forEach((w, i) => view.setUint32(fogAt + i * layout.fog.stride, w >>> 0, true));
  return buffer;
}

/** A decoded snapshot: from a world, or (shorthand) just agents. */
export function testSnapshot(tick: number, world: TestWorld | TestAgent[] = {}): Snapshot {
  return decodeSnapshot(packSnapshot(tick, Array.isArray(world) ? { agents: world } : world), TEST_LAYOUT);
}
