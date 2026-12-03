// The editor's tools turn pointer and key input, in meters, into document edits. They hold
// only their own gesture (the points of a road being drawn, a drag), never the document;
// `editor/start.ts` applies what they return.
import type { Flatten } from '../../bridge/mapSource';
import type { Terrain } from '../../bridge/protocol';
import type { Doc, FeatureKey, ListName, Point } from '../doc/doc';
import type { ToolChoice, Vertex } from '../doc/store';
import type { Sketch } from '../doc/sketch';
import type { Range, StyleInfo } from '../doc/style';

export type { Range, Sketch, StyleInfo };

export type EditorContext = {
  doc: Doc;
  selection: readonly FeatureKey[];
  vertex: Vertex | undefined;
  /** Screen px per meter: what's near the pointer is measured in px. */
  zoom: number;
  flatten: Flatten;
  style: StyleInfo;
  hidden: readonly ListName[];
  locked: readonly ListName[];
  /** The terrain of the cell under a point, from the latest compile (may lag an edit). */
  terrainAt: (p: Point) => Terrain | undefined;
  ranges: readonly Range[];
};

/** The keys held during a pointer event, and its click count (2 for a double click). */
export type Modifiers = { alt: boolean; shift: boolean; ctrl: boolean; clicks: number };

export const NO_MODIFIERS: Modifiers = { alt: false, shift: false, ctrl: false, clicks: 1 };

/** What a tool asks for. Edits with the same `group` are one undo step. */
export type Effect =
  | { kind: 'edit'; doc: Doc; label: string; group?: string }
  | { kind: 'select'; selection: FeatureKey[] }
  | { kind: 'vertex'; vertex: Vertex | undefined }
  | { kind: 'status'; text: string };

export interface EditorTool {
  readonly choice: ToolChoice;
  /** A left button press. */
  down(at: Point, context: EditorContext, modifiers: Modifiers): Effect[];
  /** The pointer moved, with the button held or not. */
  move(at: Point, context: EditorContext, modifiers: Modifiers): Effect[];
  /** The left button was released. */
  up(at: Point, context: EditorContext, modifiers: Modifiers): Effect[];
  /** A key press (`KeyboardEvent.key`). */
  key(key: string, context: EditorContext, modifiers: Modifiers): Effect[];
  sketches(context: EditorContext): Sketch[];
}

/** How near the pointer something must be to be hit, in screen px. */
export const REACH_PX = 8;

export function reach(context: EditorContext): number {
  return REACH_PX / context.zoom;
}

/** A drag starts once the pointer has moved this far, in screen px. */
export const DRAG_PX = 4;

export function edit(doc: Doc, label: string, group?: string): Effect {
  return group === undefined ? { kind: 'edit', doc, label } : { kind: 'edit', doc, label, group };
}
