// What a tool draws while it's used (the canvas paints it over the map).
import type { Point } from './doc';
import type { Range } from './style';

export type Sketch =
  | { kind: 'path'; points: Point[]; closed: boolean; smooth: boolean; corners: number[]; width: number }
  | { kind: 'rect'; rect: [number, number, number, number]; hint: 'ok' | 'blocked' }
  | { kind: 'measure'; from: Point; to: Point; rings: readonly Range[] }
  | { kind: 'cut'; points: Point[] }
  | { kind: 'snap'; at: Point };
