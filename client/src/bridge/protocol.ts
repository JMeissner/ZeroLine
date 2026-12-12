// Messages between the main thread and the sim worker, and the shared types they carry.
import type {
  AbilityDef,
  AbilityLook,
  Breach,
  Briefing,
  Catalog,
  CatalogObjective,
  CatalogAbility,
  CatalogClass,
  CatalogSideAbilities,
  CatalogMission,
  CatalogStructure,
  CatalogUnit,
  CatalogWeapon,
  Cell,
  CellArea,
  Command,
  ContentDef,
  Defense,
  DefenseStructure,
  DestructibleDef,
  DoctrineDef,
  DestructibleId,
  EntryDef,
  Layout,
  LegendEntry,
  Look,
  MapDef,
  MissionResult,
  MissionSetup,
  Moment,
  ObjectiveDef,
  Order,
  Place,
  Prep,
  PresentationEvent,
  Report,
  ScoreCard,
  SectorDef,
  SightGridInfo,
  SimStatus,
  SnapshotLayout,
  SquadOrder,
  SquadRef,
  StagingPointDef,
  StructureRef,
  SuppliesDef,
  Tactic,
  Target,
  TargetDef,
  Terrain,
  Tier,
  Vec2,
  View,
  WaveDef,
  WaveGroupDef,
  Why,
  ZoneRef,
} from '../generated/sim-wasm/sim_wasm';

export type {
  AbilityDef,
  AbilityLook,
  Breach,
  Briefing,
  Catalog,
  CatalogObjective,
  CatalogAbility,
  CatalogClass,
  CatalogSideAbilities,
  CatalogMission,
  CatalogStructure,
  CatalogUnit,
  CatalogWeapon,
  Cell,
  CellArea,
  Command,
  ContentDef,
  Defense,
  DefenseStructure,
  DestructibleDef,
  DoctrineDef,
  DestructibleId,
  EntryDef,
  Layout,
  LegendEntry,
  Look,
  MapDef,
  MissionResult,
  MissionSetup,
  Moment,
  ObjectiveDef,
  Order,
  Place,
  Prep,
  PresentationEvent,
  Report,
  ScoreCard,
  SectorDef,
  SightGridInfo,
  SimStatus,
  SnapshotLayout,
  SquadOrder,
  SquadRef,
  StagingPointDef,
  StructureRef,
  SuppliesDef,
  Tactic,
  Target,
  TargetDef,
  Terrain,
  Tier,
  Vec2,
  View,
  WaveDef,
  WaveGroupDef,
  Why,
  ZoneRef,
};

/** The view the player starts with: the defender's. */
export const DEFAULT_VIEW: View = { kind: 'side', side: 'defender' };

/** One step's presentation events, with the tick the step started at. */
export type TickEvents = { tick: number; events: PresentationEvent[] };

/** The slice has one player. */
export const PLAYER = 0;

/** Speed multipliers the worker runs at. The pause menu stops the worker's clock (plan
 * M11.1, Decision 6); the game itself has no pause key. */
export const SPEEDS = [0.5, 1, 2, 4] as const;
export type Speed = (typeof SPEEDS)[number];

/** The tutorial's fast-forward (plan M12, Decision 5): not one of `SPEEDS`, so the player
 * can't pick it. */
export const FAST_FORWARD = 8;
/** A speed the worker runs at: the player's, or the tutorial's fast-forward. */
export type ClockSpeed = Speed | typeof FAST_FORWARD;

/** The worker's clock: running or paused, and its speed. */
export type Clock = { kind: 'running' | 'paused'; speed: ClockSpeed };

export type ToWorker =
  | { kind: 'init'; content: ContentDef; map: MapDef; mission: MissionSetup; seed: bigint }
  | { kind: 'setSpeed'; speed: ClockSpeed }
  /** Stops or restarts the clock; the battle stays as it is. */
  | { kind: 'setPaused'; paused: boolean }
  /** Which side's picture the snapshots show (not game state: no Command). */
  | { kind: 'setView'; view: View }
  /** Applied in the next step the worker runs. */
  | { kind: 'commands'; commands: Command[] }
  /** A new battle on the same content and map, with its own seed: `ready` and a snapshot
   * follow. */
  | { kind: 'restart'; mission: MissionSetup; seed: bigint };

export type FromWorker =
  | { kind: 'ready'; status: SimStatus; layout: SnapshotLayout; clock: Clock; catalog: Catalog }
  | {
      kind: 'snapshot';
      /** A packed snapshot (see `layout`), transferred, not copied. */
      buffer: ArrayBuffer;
      clock: Clock;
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
  /** The clock was paused, resumed or sped up (snapshots stop while it's paused). */
  | { kind: 'clock'; clock: Clock }
  | { kind: 'error'; message: string };
