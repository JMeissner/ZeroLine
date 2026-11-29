// Messages between the main thread and the sim worker.
import type {
  CellArea,
  DestructibleDef,
  EntryDef,
  LegendEntry,
  MapDef,
  SectorDef,
  Setup,
  SimStatus,
  SnapshotLayout,
  Terrain,
} from '../generated/sim-wasm/sim_wasm';

export type { CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, SectorDef, Setup, SimStatus, SnapshotLayout, Terrain };

/** Speed multipliers the worker runs at. No pause: the slice uses speed controls only. */
export const SPEEDS = [0.5, 1, 2, 4] as const;
export type Speed = (typeof SPEEDS)[number];

export type ToWorker = { kind: 'init'; map: MapDef; setup: Setup; seed: bigint } | { kind: 'setSpeed'; speed: Speed };

export type FromWorker =
  | { kind: 'ready'; status: SimStatus; layout: SnapshotLayout; speed: Speed }
  | {
      kind: 'snapshot';
      /** A packed snapshot (see `layout`), transferred, not copied. */
      buffer: ArrayBuffer;
      speed: Speed;
      /** Real time between ticks at the current speed. */
      tickMs: number;
      /** Recent mean time of one `step()`. */
      stepMs: number;
    }
  | { kind: 'error'; message: string };
