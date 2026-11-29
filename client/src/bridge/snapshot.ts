// Decodes packed snapshots. The layout comes from sim.wasm (`snapshotLayout()`, sent in the
// worker's `ready` message); nothing here repeats it. Agents are read through typed-array
// views without copying; the few hundred squads are decoded into objects.
import type { SnapshotLayout, SquadRef, Vec2 } from './protocol';

/** Offsets in 4-byte words, relative to one agent record. */
export type AgentFields = {
  stride: number;
  prevX: number;
  prevY: number;
  x: number;
  y: number;
  style: number;
};

/** Sides, as packed in bits 0–7 of an agent's style and bits 16–23 of a squad's info. */
export const Side = { Defender: 0, Attacker: 1 } as const;
export type Side = (typeof Side)[keyof typeof Side];

/** Squad statuses, in the order of their codes in bits 24–31 of a squad's info. */
export const SQUAD_STATUSES = ['holding', 'moving', 'arrived', 'noRoute'] as const;
export type SquadStatus = (typeof SQUAD_STATUSES)[number];

export type SquadView = {
  ref: SquadRef;
  side: Side;
  /** Index into the catalog's units. */
  unit: number;
  centroid: Vec2;
  status: SquadStatus;
  /** Where it was ordered to; its centroid while holding. */
  target: Vec2;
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
  squads: SquadView[];
  /** Per destructible, in map order: whether it's destroyed. */
  destroyed: boolean[];
};

export function sideOf(style: number): Side {
  return (style & 0xff) as Side;
}

/** The agent's squad, as the low 16 bits of its `SquadRef.index`. */
export function squadSlotOf(style: number): number {
  return style >>> 16;
}

export function sameSquad(a: SquadRef | undefined, b: SquadRef | undefined): boolean {
  return a !== undefined && b !== undefined && a.index === b.index && a.version === b.version;
}

const WORD = 4;

export function decodeSnapshot(buffer: ArrayBuffer, layout: SnapshotLayout): Snapshot {
  const { header, agent, squad, destructible } = layout;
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

  const squadsAt = header.bytes + agentCount * agent.stride;
  const destructiblesAt = squadsAt + squadCount * squad.stride;
  const expected = destructiblesAt + destructibleCount * destructible.stride;
  if (buffer.byteLength !== expected) {
    throw new Error(
      `snapshot is ${buffer.byteLength} bytes, expected ${expected} for ${agentCount} agents, ` +
        `${squadCount} squads and ${destructibleCount} destructibles`,
    );
  }

  const squads: SquadView[] = [];
  for (let i = 0; i < squadCount; i++) {
    const at = squadsAt + i * squad.stride;
    const info = word(at + squad.info);
    squads.push({
      ref: { index: word(at + squad.index), version: word(at + squad.version) },
      unit: info & 0xffff,
      side: ((info >>> 16) & 0xff) as Side,
      status: SQUAD_STATUSES[info >>> 24] ?? 'holding',
      centroid: { x: float(at + squad.centroidX), y: float(at + squad.centroidY) },
      target: { x: float(at + squad.targetX), y: float(at + squad.targetY) },
    });
  }
  const destroyed: boolean[] = [];
  for (let i = 0; i < destructibleCount; i++) {
    destroyed.push(word(destructiblesAt + i * destructible.stride + destructible.state) === 1);
  }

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
    },
    squads,
    destroyed,
  };
}
