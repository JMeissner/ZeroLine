import type { Container } from 'pixi.js';
import type { CellArea, SquadRef, StructureRef, ZoneRef } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import type { Camera } from './camera';

/** What a layer gets each frame. */
export type Frame = {
  /** The newest snapshot, or undefined before the first one. */
  snapshot: Snapshot | undefined;
  /** How far between the snapshot's previous and current positions to draw, in [0, 1]. */
  alpha: number;
  /** For keeping line widths and labels at a constant size on screen. */
  camera: Camera;
  /** What the active tool has selected, and the shape it's drawing. */
  marks: Marks;
};

/** What the active tool shows on the battlefield: what's selected (one at most) and the
 * shape it's drawing (a zone being dragged, a structure's footprint). */
export type Marks = {
  squad: SquadRef | undefined;
  zone: ZoneRef | undefined;
  structure: StructureRef | undefined;
  shape: { kind: 'zone' | 'footprint'; area: CellArea; blocked: boolean } | undefined;
};

export const NO_MARKS: Marks = { squad: undefined, zone: undefined, structure: undefined, shape: undefined };

/** One part of the battlefield picture, drawn in world units (meters) under the camera. */
export interface Layer {
  readonly container: Container;
  update(frame: Frame): void;
  destroy(): void;
}
