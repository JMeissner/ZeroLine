// Decodes packed snapshots without copying. The layout comes from sim.wasm
// (`snapshotLayout()`, sent in the worker's `ready` message); nothing here repeats it.
import type { SnapshotLayout } from './protocol';

/** Offsets in 4-byte words, relative to one agent record. */
export type AgentFields = {
  stride: number;
  prevX: number;
  prevY: number;
  x: number;
  y: number;
  style: number;
};

/** One tick's view of the battlefield. `floats` and `words` share one buffer. */
export type Snapshot = {
  tick: number;
  agentCount: number;
  /** Agent records as floats: read positions with `floats[i * fields.stride + fields.x]`. */
  floats: Float32Array;
  /** The same records as u32: read styles with `words[i * fields.stride + fields.style]`. */
  words: Uint32Array;
  fields: AgentFields;
};

/** Sides, as packed in bits 0–7 of an agent's style. */
export const Side = { Defender: 0, Attacker: 1 } as const;
export type Side = (typeof Side)[keyof typeof Side];

export function sideOf(style: number): Side {
  return (style & 0xff) as Side;
}

const WORD = 4;

export function decodeSnapshot(buffer: ArrayBuffer, layout: SnapshotLayout): Snapshot {
  const header = new DataView(buffer);
  if (buffer.byteLength < layout.headerBytes) throw new Error(`snapshot too short: ${buffer.byteLength} bytes`);

  const version = header.getUint32(0, true);
  if (version !== layout.version) {
    throw new Error(`snapshot version ${version}, but the layout is version ${layout.version}; rebuild sim.wasm`);
  }
  const tick = header.getUint32(4, true);
  const agentCount = header.getUint32(8, true);

  const expected = layout.headerBytes + agentCount * layout.agentStride;
  if (buffer.byteLength !== expected) {
    throw new Error(`snapshot is ${buffer.byteLength} bytes, expected ${expected} for ${agentCount} agents`);
  }

  const words = (agentCount * layout.agentStride) / WORD;
  return {
    tick,
    agentCount,
    floats: new Float32Array(buffer, layout.headerBytes, words),
    words: new Uint32Array(buffer, layout.headerBytes, words),
    fields: {
      stride: layout.agentStride / WORD,
      prevX: layout.prevX / WORD,
      prevY: layout.prevY / WORD,
      x: layout.x / WORD,
      y: layout.y / WORD,
      style: layout.style / WORD,
    },
  };
}
