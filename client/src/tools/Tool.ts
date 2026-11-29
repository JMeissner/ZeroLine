// Tools turn world-space clicks into Commands. They hold only their own selection, never
// game state, and never import render/ or ui/ (app/ wires them up).
import type { Catalog, Command, DestructibleDef, SquadRef, Vec2 } from '../bridge/protocol';
import type { SquadView } from '../bridge/snapshot';

/** What a tool may look at when it's clicked: the latest picture, from bridge/. */
export type ToolContext = {
  squads: readonly SquadView[];
  destructibles: readonly DestructibleDef[];
  /** Per destructible: whether it's destroyed. */
  destroyed: readonly boolean[];
  cellSize: number;
  catalog: Catalog;
};

/** The keys held during a click. */
export type Modifiers = { shift: boolean };

/** What a tool shows while active. */
export type ToolPreview = { selected: SquadRef | undefined };

export type ToolKind = 'move' | 'demolish';

export interface Tool {
  readonly kind: ToolKind;
  /** A left click at `at` (meters). Returns the commands to send (often none). */
  onPointerDown(at: Vec2, context: ToolContext, modifiers?: Modifiers): Command[];
  /** A key press (`KeyboardEvent.key`). */
  onKey(key: string): void;
  /** A new picture of the battlefield (a selected squad may be gone, or out of sight). */
  update(context: ToolContext): void;
  preview(): ToolPreview;
}
