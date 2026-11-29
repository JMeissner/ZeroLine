// Test helpers: build packed snapshots by hand. Production code gets its layout from
// sim.wasm; tests use this copy of it (pinned on the Rust side by a golden-bytes test).
import type { SnapshotLayout, SquadRef } from './protocol';
import { decodeSnapshot, SQUAD_STATUSES, type Side, type Snapshot, type SquadStatus } from './snapshot';

export const TEST_LAYOUT: SnapshotLayout = {
  version: 2,
  header: { bytes: 20, version: 0, tick: 4, agentCount: 8, squadCount: 12, destructibleCount: 16 },
  agent: { stride: 20, prevX: 0, prevY: 4, x: 8, y: 12, style: 16 },
  squad: { stride: 28, index: 0, version: 4, info: 8, centroidX: 12, centroidY: 16, targetX: 20, targetY: 24 },
  destructible: { stride: 4, state: 0 },
};

export type TestAgent = { prev: [number, number]; pos: [number, number]; side: Side; squadSlot?: number };

export type TestSquad = {
  ref: SquadRef;
  side: Side;
  unit: number;
  status: SquadStatus;
  centroid: [number, number];
  /** Defaults to the centroid. */
  target?: [number, number];
};

export type TestWorld = { agents?: TestAgent[]; squads?: TestSquad[]; destroyed?: boolean[] };

export function packSnapshot(tick: number, world: TestWorld, layout = TEST_LAYOUT): ArrayBuffer {
  const { agents = [], squads = [], destroyed = [] } = world;
  const { header, agent, squad, destructible } = layout;
  const squadsAt = header.bytes + agents.length * agent.stride;
  const destructiblesAt = squadsAt + squads.length * squad.stride;
  const buffer = new ArrayBuffer(destructiblesAt + destroyed.length * destructible.stride);
  const view = new DataView(buffer);
  view.setUint32(header.version, layout.version, true);
  view.setUint32(header.tick, tick, true);
  view.setUint32(header.agentCount, agents.length, true);
  view.setUint32(header.squadCount, squads.length, true);
  view.setUint32(header.destructibleCount, destroyed.length, true);
  agents.forEach((a, i) => {
    const at = header.bytes + i * agent.stride;
    view.setFloat32(at + agent.prevX, a.prev[0], true);
    view.setFloat32(at + agent.prevY, a.prev[1], true);
    view.setFloat32(at + agent.x, a.pos[0], true);
    view.setFloat32(at + agent.y, a.pos[1], true);
    view.setUint32(at + agent.style, a.side | ((a.squadSlot ?? 0) << 16), true);
  });
  squads.forEach((s, i) => {
    const at = squadsAt + i * squad.stride;
    const target = s.target ?? s.centroid;
    const info = (s.unit | (s.side << 16) | (SQUAD_STATUSES.indexOf(s.status) << 24)) >>> 0;
    view.setUint32(at + squad.index, s.ref.index, true);
    view.setUint32(at + squad.version, s.ref.version, true);
    view.setUint32(at + squad.info, info, true);
    view.setFloat32(at + squad.centroidX, s.centroid[0], true);
    view.setFloat32(at + squad.centroidY, s.centroid[1], true);
    view.setFloat32(at + squad.targetX, target[0], true);
    view.setFloat32(at + squad.targetY, target[1], true);
  });
  destroyed.forEach((d, i) => view.setUint32(destructiblesAt + i * destructible.stride, d ? 1 : 0, true));
  return buffer;
}

/** A decoded snapshot: from a world, or (shorthand) just agents. */
export function testSnapshot(tick: number, world: TestWorld | TestAgent[] = {}): Snapshot {
  return decodeSnapshot(packSnapshot(tick, Array.isArray(world) ? { agents: world } : world), TEST_LAYOUT);
}
