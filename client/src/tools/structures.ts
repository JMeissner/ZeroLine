// A structure's footprint and price, as the sim's `StructureKind` has them, and the line a
// drag lays. Pure.
import type { CatalogStructure, CellArea, Vec2 } from '../bridge/protocol';
import { cellOf } from './geometry';

/** Its footprint in cells, turned 90° or not; a line `length` cells long (its default
 * without one). */
export function structureSize(def: CatalogStructure, turned: boolean, length?: number): { width: number; height: number } {
  const shape = def.shape;
  const [width, height] = shape.kind === 'fixed' ? [shape.width, shape.height] : [length ?? shape.length.default, shape.thickness];
  return turned ? { width: height, height: width } : { width, height };
}

/** What `area` of it costs: a piece, or a line that long (its longer side). */
export function structureCost(def: CatalogStructure, area: { width: number; height: number }): number {
  return def.shape.kind === 'fixed' ? def.cost : def.cost * Math.max(area.width, area.height);
}

/** The least one costs: a piece, or the shortest line. */
export function cheapest(def: CatalogStructure): number {
  return def.shape.kind === 'fixed' ? def.cost : def.cost * def.shape.length.min;
}

/** A line laid by a drag. */
export type Line = { area: CellArea; turned: boolean; length: number };

/**
 * The line a drag from `from` to `to` (m) lays: from the start cell along the drag's main
 * axis (down when it went further down than across: turned), as long as the drag, within
 * the line's bounds and what `budget` pays for (never under its shortest). None for a
 * fixed shape.
 */
export function lineAlong(def: CatalogStructure, from: Vec2, to: Vec2, cellSize: number, budget: number): Line | undefined {
  const shape = def.shape;
  if (shape.kind !== 'line') return undefined;
  const start = cellOf(from, cellSize);
  const end = cellOf(to, cellSize);
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const turned = Math.abs(dy) > Math.abs(dx);
  const along = turned ? dy : dx;
  const affordable = def.cost > 0 ? Math.floor(budget / def.cost) : shape.length.max;
  const length = Math.max(shape.length.min, Math.min(Math.abs(along) + 1, shape.length.max, affordable));
  const first = along >= 0 ? 0 : -(length - 1);
  const across = Math.floor((shape.thickness - 1) / 2);
  const area = turned
    ? { x: start.x - across, y: start.y + first, width: shape.thickness, height: length }
    : { x: start.x + first, y: start.y - across, width: length, height: shape.thickness };
  return { area, turned, length };
}
