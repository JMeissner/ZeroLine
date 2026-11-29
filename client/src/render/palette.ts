// Battlefield colors. Placeholder palette after design-research §D.1 (blue water, green
// forest, gray buildings, brown hills); the final one comes with the art pass (M11).
import type { Terrain } from '../bridge/protocol';

/** A `Record`, so a new terrain kind is a compile error until it has a color. */
export const TERRAIN_COLORS: Record<Terrain, number> = {
  open: 0x56643f,
  road: 0x8a8170,
  forest: 0x2f4a2a,
  water: 0x3d6a8c,
  ford: 0x6c94ab,
  hill: 0x7a6544,
};

export const HILL_CONTOUR = 0x4f3f26;
export const BRIDGE = 0x8f8678;
export const BRIDGE_EDGE = 0x5a5348;
export const BUILDING = 0x8a8d90;
export const BUILDING_EDGE = 0x45484b;
/** What a destroyed building leaves. */
export const RUBBLE = 0x8a7a62;
export const RUBBLE_EDGE = 0x5c4f3d;
export const SECTOR_LINE = 0xe8ecd8;
export const SECTOR_LABEL = 0xf2f4ea;
/** Agent dots by side (defender, attacker), and the selected squad's. */
export const SIDE_TINT = [0x8cc4ff, 0xff8466] as const;
export const SELECTED_TINT = [0xe6f4ff, 0xfff0c2] as const;
/** The selected squad's ring, and the line to its order's target. */
export const SELECTION = 0xfff0c2;
export const ORDER_LINE = 0xffe08a;
