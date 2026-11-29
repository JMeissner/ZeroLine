// Test helpers: build packed snapshots by hand. Production code gets its layout from
// sim.wasm; tests use this copy of it (pinned on the Rust side by a golden-bytes test).
import type { SnapshotLayout } from './protocol';
import { decodeSnapshot, type Side, type Snapshot } from './snapshot';

export const TEST_LAYOUT: SnapshotLayout = {
  version: 1,
  headerBytes: 12,
  agentStride: 20,
  prevX: 0,
  prevY: 4,
  x: 8,
  y: 12,
  style: 16,
};

export type TestAgent = { prev: [number, number]; pos: [number, number]; side: Side };

export function packSnapshot(tick: number, agents: TestAgent[], layout = TEST_LAYOUT): ArrayBuffer {
  const buffer = new ArrayBuffer(layout.headerBytes + agents.length * layout.agentStride);
  const view = new DataView(buffer);
  view.setUint32(0, layout.version, true);
  view.setUint32(4, tick, true);
  view.setUint32(8, agents.length, true);
  agents.forEach((agent, i) => {
    const at = layout.headerBytes + i * layout.agentStride;
    view.setFloat32(at + layout.prevX, agent.prev[0], true);
    view.setFloat32(at + layout.prevY, agent.prev[1], true);
    view.setFloat32(at + layout.x, agent.pos[0], true);
    view.setFloat32(at + layout.y, agent.pos[1], true);
    view.setUint32(at + layout.style, agent.side, true);
  });
  return buffer;
}

export function testSnapshot(tick: number, agents: TestAgent[]): Snapshot {
  return decodeSnapshot(packSnapshot(tick, agents), TEST_LAYOUT);
}
