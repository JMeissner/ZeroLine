// Battlefield colors. Placeholder palette after design-research §D.1 (blue water, green
// forest, gray buildings, brown hills); the final one comes with the art pass (M11).
import type { Terrain } from '../bridge/protocol';
import type { Visual } from '../bridge/snapshot';
import type { Shade } from './rubble';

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
/** A road's line (placeholder: M11.3 restyles it). */
export const ROAD = TERRAIN_COLORS.road;
export const BRIDGE = 0x8f8678;
export const BRIDGE_EDGE = 0x5a5348;
export const BUILDING = 0x8a8d90;
export const BUILDING_EDGE = 0x45484b;
/** What a destroyed building leaves: dust, its broken walls, and debris (`rubble.ts`). */
export const RUBBLE = 0x8a7a62;
export const RUBBLE_EDGE = 0x5c4f3d;
export const RUBBLE_CHUNKS: Record<Shade, number> = {
  stone: 0xb5a98f,
  dark: 0x4f453a,
  brick: 0x93604a,
};
export const SECTOR_LINE = 0xe8ecd8;
export const SECTOR_LABEL = 0xf2f4ea;
/** Territory: each sector washed in its holder's side color (`SIDE_TINT`, so a red wash
 * means red dots) at this opacity; the taker's color over it, up to this opacity at full
 * capture progress; a sector that changed hands flashes up to this opacity. */
export const WASH_ALPHA = 0.18;
export const CAPTURE_ALPHA = 0.3;
export const SECTOR_FLASH_ALPHA = 0.45;
/** The front line: borders between sectors different sides hold. */
export const FRONT_LINE = 0xfff3d6;
/** A rally point flag's pole. */
export const FLAG_POLE = 0xe8ecd8;
/** Agent dots by side (defender, attacker), and the selected squad's. */
export const SIDE_TINT = [0x8cc4ff, 0xff8466] as const;
export const SELECTED_TINT = [0xe6f4ff, 0xfff0c2] as const;
/** How a dot's state changes its side color (moved `amount` toward `toward`) and size. */
export const DOT_STATE: Record<Visual, { toward: number; amount: number; scale: number }> = {
  steady: { toward: 0x000000, amount: 0, scale: 1 },
  suppressed: { toward: 0x000000, amount: 0.3, scale: 1 },
  pinned: { toward: 0x000000, amount: 0.55, scale: 0.75 },
  routing: { toward: 0xffffff, amount: 0.65, scale: 1 },
};
/** A building's outline in its holder's side color (defender, attacker). */
export const HOLDER_TINT = [0x8cc4ff, 0xff8466] as const;
/** The selected squad's ring, and the line to its order's target. */
export const SELECTION = 0xfff0c2;
export const ORDER_LINE = 0xffe08a;
/** Hidden ground in the fog: a dark veil (color, opacity). */
export const FOG = 0x0c1014;
export const FOG_ALPHA = 0.42;
/** Tracers by the shooter's side (defender, attacker). */
export const TRACER_TINT = [0xd8f0ff, 0xffd2a0] as const;
/** A hit's flash, a miss's puff, a blast's ring, a dead soldier's mark. */
export const HIT_FLASH = 0xfff6d0;
export const MISS_PUFF = 0xb8b2a2;
export const BLAST = 0xffb04a;
export const DEATH_MARK = 0x1a1612;
/** The selected squad's sight and weapon range circles. */
export const SIGHT_RING = 0x9fd0ff;
export const RANGE_RING = 0xffb877;
/** Zones by side (defender, attacker): outline and fill (the selected one brighter). */
export const ZONE_TINT = [0x8cc4ff, 0xff8466] as const;
export const ZONE_FILL_ALPHA = 0.12;
export const ZONE_SELECTED_ALPHA = 0.28;
export const ZONE_LABEL = 0xf2f4ea;
/** Structures: sandbags, a roadblock (with stripes), a minefield's dots. */
export const SANDBAGS = 0x9a7b4f;
export const SANDBAGS_EDGE = 0x5e4a2c;
export const ROADBLOCK = 0x2c2c2a;
export const ROADBLOCK_STRIPE = 0xd8c040;
export const MINES = 0xd05a44;
/** A tool's shape: where it would go, and where it can't. */
export const PREVIEW_OK = 0xfff0c2;
export const PREVIEW_BLOCKED = 0xff4a3a;
/** Outside the deployment area in prep: a dark veil (color, opacity). */
export const DEPLOY_DIM = 0x07090b;
export const DEPLOY_DIM_ALPHA = 0.5;
/** The attacker's entry points in prep. */
export const ENTRY_ARROW = 0xff8466;
/** The enemy commander's plan (the intel arrow): in the attacker's color, so it reads as
 * "theirs"; its opacity, a report's flash on top, and the reserve's thinner arrow. */
export const INTEL = SIDE_TINT[1];
export const INTEL_ALPHA = 0.55;
export const INTEL_FLASH_ALPHA = 0.4;
export const INTEL_RESERVE = 0xffc2a8;
/** Abilities in flight: the warning circle or corridor in the caster's side color (defender,
 * attacker); its fill once landing; a reveal's thin circle. */
export const STRIKE_TINT = SIDE_TINT;
export const STRIKE_FILL_ALPHA = 0.12;
export const REVEAL_ALPHA = 0.7;

/** The debrief: the player's squads that broke or were destroyed, and the sectors lost. */
export const DEBRIEF_MARK = 0xfff0c2;
export const DEBRIEF_LOSS = 0xff6a4a;
/** The objective: the sectors to keep, and the bridges to blow (their wiring). */
export const KEEP_LINE = 0xffd36a;
export const WIRE_RING = 0xffd36a;
/** The enemy's approaches in prep: solid, in the UI's attacker red; the road's name in
 * ink. */
export const APPROACH = 0xc8231d;
export const APPROACH_LABEL = 0x16201a;
export const APPROACH_HALO = 0xf4f6f1;
