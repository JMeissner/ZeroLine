import type { Drawing } from '../../bridge/mapSource';

/** A building's or bridge's paint, from `content/map-style.json`: a fill and its edge (m). */
export type StructurePaint = {
  fill: string;
  alpha?: number;
  edge: { color: string; width: number; alpha?: number };
};

/** How a map looks: its drawing (`content/maps/<name>.drawing.json`), and the paint of its
 * buildings and bridges, which the game draws itself because they change in play. */
export type MapLook = {
  drawing: Drawing;
  buildings: StructurePaint;
  bridges: StructurePaint;
};
