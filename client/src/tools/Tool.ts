// Tools turn world-space pointer input into Commands. They hold only their own selection
// and drag, never game state, and never import render/ or ui/ (app/ wires them up).
import type { Catalog, Cell, CellArea, Command, DestructibleDef, SquadRef, StructureRef, Vec2, ZoneRef } from '../bridge/protocol';
import type { AbilityView, Phase, Side, SquadView, StructureView, ZoneView } from '../bridge/snapshot';
import type { AirThreat } from './airThreats';

/** What a tool may look at: the latest picture, from bridge/, and the map's facts. */
export type ToolContext = {
  squads: readonly SquadView[];
  zones: readonly ZoneView[];
  structures: readonly StructureView[];
  destructibles: readonly DestructibleDef[];
  /** Per destructible: whether it's destroyed. */
  destroyed: readonly boolean[];
  cellSize: number;
  /** The map's size in cells. */
  mapWidth: number;
  mapHeight: number;
  catalog: Catalog;
  /** The side the player commands. */
  player: Side;
  phase: Phase;
  /** What the player has left to buy with: the budget in prep, then its Supplies. */
  supplies: number;
  /** Whether cell `(x, y)` is in the player's deployment area. */
  deployable: (x: number, y: number) => boolean;
  /** The player's abilities' readiness. */
  abilities: readonly AbilityView[];
  /** The player's map symbols while zoomed out (none otherwise), drawn over the squads. */
  symbols: readonly SymbolTarget[];
};

/** One of the player's map symbols: its box (m) and the squads it stands for, in order. */
export type SymbolTarget = { box: { x: number; y: number; width: number; height: number }; squads: readonly SquadRef[] };

/** The keys held during a click. */
export type Modifiers = { shift: boolean; ctrl?: boolean };

/** What the player has picked: one or more own squads (never none), a zone or a structure. */
export type Selection =
  | { kind: 'squads'; refs: readonly SquadRef[] }
  | { kind: 'zone'; ref: ZoneRef }
  | { kind: 'structure'; ref: StructureRef };

/** A hint, never the rule: the sim decides, and says why when it refuses. */
export type Hint = 'ok' | 'blocked';

/** What a click with a squad selected orders it to do. */
export type OrderKind = 'advance' | 'assault' | 'wire' | 'send' | 'build';

/** A shape a tool draws while it's used: the selection window (`window`, its corners, m), a
 * zone being dragged, a structure's footprint, an
 * ability's circle under the pointer, its corridor (m), an emplaced gun's field of fire
 * (`arc`: from `center` toward `toward`, `arc` degrees wide, `range` m deep), or the order a
 * click would give the
 * selected squad (an arrow from it to the pointer; `bridge`: the bridge it would wire;
 * `zone`: where its zone would go with it). */
export type Shape =
  | { kind: 'window'; from: Vec2; to: Vec2 }
  | { kind: 'zone' | 'footprint'; area: CellArea; hint: Hint }
  | { kind: 'line'; from: Cell; to: Cell; hint: Hint }
  | { kind: 'circle'; center: Vec2; radius: number; hint: Hint }
  | { kind: 'corridor'; from: Vec2; to: Vec2; width: number; hint: Hint }
  | { kind: 'arc'; center: Vec2; toward: Vec2; arc: number; range: number; hint: Hint }
  | { kind: 'order'; from: Vec2; to: Vec2; order: OrderKind; bridge: number | undefined; zone: CellArea | undefined; hint: Hint };

/** What an ability tool shows besides its shape (plan M15, Decision 11): the player's
 * buildings it's cast from, how far each reaches and when it's ready; its plane's way in
 * (air entry, turn, the run's start and end); the air entries its planes fly from. */
export type Aim = {
  assets: readonly AimAsset[];
  path: readonly Vec2[] | undefined;
  entries: readonly Vec2[];
  /** The known enemy AA that reaches the ability's aircraft (plan M19), and the stretches of
   * `path` they cover; none for an ability nothing flies. */
  threats: readonly AirThreat[];
  exposed: readonly (readonly Vec2[])[];
};

/** One of the player's buildings an ability is cast from: its middle and half its size
 * (m), its reach (none: anywhere), whether it could fire (loaded and ready), and its
 * reload and ammo left (none: unlimited). */
export type AimAsset = { at: Vec2; half: number; range: number | undefined; usable: boolean; readyInTicks: number; ammo: number | undefined };

/** What a click would put down, and where, so the battlefield can ring how far it sees and
 * fires: a squad of `unit` at `at` (an emplaced gun facing `toward`, once the drag gives it
 * a way), or a structure centered at `at`. */
export type Placing =
  | { kind: 'unit'; unit: number; at: Vec2; toward: Vec2 | undefined }
  | { kind: 'structure'; structure: number; at: Vec2 };

/** What a tool shows while active. */
export type ToolPreview = { selection: Selection | undefined; shape: Shape | undefined; aim?: Aim | undefined; placing?: Placing | undefined };

export type ToolKind = 'select' | 'deploy' | 'recruit' | 'build' | 'construct' | 'demolish' | 'ability';

export const NO_PREVIEW: ToolPreview = { selection: undefined, shape: undefined };

export interface Tool {
  readonly kind: ToolKind;
  /** A left button press at `at` (meters). Returns the commands to send (often none). The
   * right button is the select tool's alone (`SelectTool.order`); for the others it puts them
   * away. */
  onPointerDown(at: Vec2, context: ToolContext, modifiers?: Modifiers): Command[];
  /** The pointer moved (with the button held or not). */
  onPointerMove(at: Vec2, context: ToolContext, modifiers?: Modifiers): void;
  /** The left button was released at `at`. */
  onPointerUp(at: Vec2, context: ToolContext): Command[];
  /** A key press (`KeyboardEvent.key`). */
  onKey(key: string, context: ToolContext): Command[];
  /** A new picture of the battlefield (a selection may be gone, or out of sight). */
  update(context: ToolContext): void;
  preview(): ToolPreview;
}
