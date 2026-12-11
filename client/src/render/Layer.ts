import type { Container } from 'pixi.js';
import type { Cell, CellArea, SquadRef, StructureRef, Vec2, ZoneRef } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import type { Camera, Rect } from './camera';

/** What a layer gets each frame. */
export type Frame = {
  /** The newest snapshot, or undefined before the first one. */
  snapshot: Snapshot | undefined;
  /** How far between the snapshot's previous and current positions to draw, in [0, 1]. */
  alpha: number;
  /** For keeping line widths and labels at a constant size on screen. */
  camera: Camera;
  /** What the camera shows, m. */
  view: Rect;
  /** What the active tool has selected, and the shape it's drawing. */
  marks: Marks;
  /** The render clock: now and when the snapshot came (`performance.now()`, ms), and how
   * long a tick takes at the current speed (ms). */
  time: FrameTime;
};

export type FrameTime = { nowMs: number; snapshotMs: number; tickMs: number };

/** The shape a tool is drawing: a zone being dragged, a structure's footprint, an ability's
 * circle or corridor (m). `blocked`: where it can't go. */
export type MarkShape =
  /** The selection window being dragged, corner to corner. */
  | { kind: 'window'; from: Vec2; to: Vec2 }
  | { kind: 'zone' | 'footprint'; area: CellArea; blocked: boolean }
  /** A line structure being laid, from cell to cell. */
  | { kind: 'line'; from: Cell; to: Cell; blocked: boolean }
  | { kind: 'circle'; center: Vec2; radius: number; blocked: boolean }
  | { kind: 'corridor'; from: Vec2; to: Vec2; width: number; blocked: boolean }
  /** An emplaced gun's field of fire: `arc` degrees wide around `center` → `toward`, `range`
   * m deep. */
  | { kind: 'arc'; center: Vec2; toward: Vec2; arc: number; range: number; blocked: boolean }
  /** The order a click would give the selected squad: an arrow, the bridge it'd wire, and
   * where its zone would go with it. */
  | {
      kind: 'order';
      from: Vec2;
      to: Vec2;
      order: 'advance' | 'assault' | 'wire' | 'send' | 'build';
      bridge: number | undefined;
      zone: CellArea | undefined;
      blocked: boolean;
    };

/** What an ability tool shows besides its shape (plan M15, Decision 11): the player's
 * buildings it's cast from (middle and half size, m; reach, none: anywhere; whether it could
 * fire; its reload and ammo, none: unlimited), an aircraft's way in (a plane's from its air
 * entry, its turn, the run's start and end; a drone's from its station), and the air entries
 * its planes fly from. And the known enemy AA that reaches its aircraft (where, and how far
 * out on the ground), with the stretches of the way in they cover (plan M19). */
export type MarkAim = {
  assets: readonly { at: Vec2; half: number; range: number | undefined; usable: boolean; readyInTicks: number; ammo: number | undefined }[];
  path: readonly Vec2[] | undefined;
  entries: readonly Vec2[];
  threats: readonly { at: Vec2; radius: number }[];
  exposed: readonly (readonly Vec2[])[];
};

/** What a click would put down, and where, so its reach is ringed: a squad of `unit` at
 * `at` (an emplaced gun facing `toward`, once it has a way), or a structure centered at
 * `at`. */
export type MarkPlacing =
  | { kind: 'unit'; unit: number; at: Vec2; toward: Vec2 | undefined }
  | { kind: 'structure'; structure: number; at: Vec2 };

/** What the active tool shows on the battlefield: what's selected (squads, or one zone or
 * structure), the shape it's drawing, an ability tool's aim, and what it's about to place. */
export type Marks = {
  squads: readonly SquadRef[];
  zone: ZoneRef | undefined;
  structure: StructureRef | undefined;
  shape: MarkShape | undefined;
  aim?: MarkAim | undefined;
  placing?: MarkPlacing | undefined;
};

export const NO_MARKS: Marks = { squads: [], zone: undefined, structure: undefined, shape: undefined };

/** One part of the battlefield picture, drawn in world units (meters) under the camera. */
export interface Layer {
  readonly container: Container;
  update(frame: Frame): void;
  destroy(): void;
}
