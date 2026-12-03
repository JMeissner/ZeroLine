// What a tool draws while it's used (the canvas paints it over the map).
import type { Point } from './doc';
import type { Range } from './style';

export type Sketch =
  | { kind: 'path'; points: Point[]; closed: boolean; smooth: boolean; corners: number[]; width: number }
  | { kind: 'rect'; rect: [number, number, number, number]; hint: 'ok' | 'blocked' }
  | { kind: 'measure'; from: Point; to: Point; rings: readonly Range[] }
  | { kind: 'cut'; points: Point[] }
  | { kind: 'snap'; at: Point }
  /** A tracing image's outline, with corner handles when it can be scaled. */
  | { kind: 'template'; corners: Point[]; handles: boolean }
  /** What an eye sees: sight cells `cell` m wide, as `[x, y, x, y, …]` cell indices. */
  | { kind: 'sight'; eye: Point; range: number; cell: number; cells: ArrayLike<number> }
  /** A box being dragged out (box select). */
  | { kind: 'marquee'; from: Point; to: Point; touch: boolean }
  /** The selection's frame: corner handles scale it, the top one turns it. */
  | { kind: 'frame'; corners: Point[]; turn: Point };
