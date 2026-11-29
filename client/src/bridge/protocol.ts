// Messages between the main thread and the sim worker, and the shared types they carry.
import type {
  Catalog,
  CatalogUnit,
  CellArea,
  Command,
  ContentDef,
  DestructibleDef,
  DestructibleId,
  EntryDef,
  LegendEntry,
  MapDef,
  Order,
  PresentationEvent,
  SectorDef,
  Setup,
  SimStatus,
  SnapshotLayout,
  SquadRef,
  Terrain,
  Vec2,
} from '../generated/sim-wasm/sim_wasm';

export type {
  Catalog,
  CatalogUnit,
  CellArea,
  Command,
  ContentDef,
  DestructibleDef,
  DestructibleId,
  EntryDef,
  LegendEntry,
  MapDef,
  Order,
  PresentationEvent,
  SectorDef,
  Setup,
  SimStatus,
  SnapshotLayout,
  SquadRef,
  Terrain,
  Vec2,
};

/** The slice has one player. */
export const PLAYER = 0;

/** Speed multipliers the worker runs at. No pause: the slice uses speed controls only. */
export const SPEEDS = [0.5, 1, 2, 4] as const;
export type Speed = (typeof SPEEDS)[number];

export type ToWorker =
  | { kind: 'init'; content: ContentDef; map: MapDef; setup: Setup; seed: bigint }
  | { kind: 'setSpeed'; speed: Speed }
  /** Applied in the next step the worker runs. */
  | { kind: 'commands'; commands: Command[] };

export type FromWorker =
  | { kind: 'ready'; status: SimStatus; layout: SnapshotLayout; speed: Speed; catalog: Catalog }
  | {
      kind: 'snapshot';
      /** A packed snapshot (see `layout`), transferred, not copied. */
      buffer: ArrayBuffer;
      speed: Speed;
      /** Real time between ticks at the current speed. */
      tickMs: number;
      /** Recent mean time of one `step()`. */
      stepMs: number;
      /** The presentation events of every step since the last snapshot, in order. */
      events: PresentationEvent[];
    }
  | { kind: 'error'; message: string };
