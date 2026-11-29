import type { Container } from 'pixi.js';
import type { SquadRef } from '../bridge/protocol';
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
  /** The squad the active tool has selected, if any. */
  selected: SquadRef | undefined;
};

/** One part of the battlefield picture, drawn in world units (meters) under the camera. */
export interface Layer {
  readonly container: Container;
  update(frame: Frame): void;
  destroy(): void;
}
