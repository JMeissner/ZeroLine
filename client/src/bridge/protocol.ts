// Messages between the main thread and the sim worker, and the shared types they carry.
import type {
  Catalog,
  CatalogUnit,
  CatalogWeapon,
  CellArea,
  Command,
  ContentDef,
  DestructibleDef,
  DestructibleId,
  EntryDef,
  LegendEntry,
  Look,
  MapDef,
  Order,
  PresentationEvent,
  SectorDef,
  Setup,
  SightGridInfo,
  SimStatus,
  SnapshotLayout,
  SquadRef,
  Terrain,
  Vec2,
  View,
} from '../generated/sim-wasm/sim_wasm';

export type {
  Catalog,
  CatalogUnit,
  CatalogWeapon,
  CellArea,
  Command,
  ContentDef,
  DestructibleDef,
  DestructibleId,
  EntryDef,
  LegendEntry,
  Look,
  MapDef,
  Order,
  PresentationEvent,
  SectorDef,
  Setup,
  SightGridInfo,
  SimStatus,
  SnapshotLayout,
  SquadRef,
  Terrain,
  Vec2,
  View,
};

/** The view the player starts with: the defender's. */
export const DEFAULT_VIEW: View = { kind: 'side', side: 'defender' };

/** One step's presentation events, with the tick the step started at. */
export type TickEvents = { tick: number; events: PresentationEvent[] };

/** The slice has one player. */
export const PLAYER = 0;

/** Speed multipliers the worker runs at. No pause: the slice uses speed controls only. */
export const SPEEDS = [0.5, 1, 2, 4] as const;
export type Speed = (typeof SPEEDS)[number];

export type ToWorker =
  | { kind: 'init'; content: ContentDef; map: MapDef; setup: Setup; seed: bigint }
  | { kind: 'setSpeed'; speed: Speed }
  /** Which side's picture the snapshots show (not game state: no Command). */
  | { kind: 'setView'; view: View }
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
      /** Living agents of both sides (the snapshot holds only the visible ones). */
      agents: number;
      /** The presentation events of every step since the last snapshot, in order. Steps
       * without events are left out. */
      events: TickEvents[];
    }
  | { kind: 'error'; message: string };
