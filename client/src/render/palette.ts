// Battlefield colors, on the map's light ground (MapTiler Basic's palette, painted from
// `content/map-style.json`): the sides in the UI's blue and red, marks in ink and amber. The
// final ones come with the art pass (M11.3).
import type { Visual } from '../bridge/snapshot';
import type { Shade } from './rubble';

/** Ink, and the light halo under text drawn on the map (the UI's `--ink` and `--paper`). */
export const INK = 0x16201a;
export const LABEL_HALO = 0xf4f6f1;
/** What a destroyed building leaves: dust, its broken walls, and debris (`rubble.ts`), darker
 * than the building's own paint. */
export const RUBBLE = 0xb8a98c;
export const RUBBLE_ALPHA = 0.85;
export const RUBBLE_EDGE = 0x7a6a52;
export const RUBBLE_CHUNKS: Record<Shade, number> = {
  stone: 0xa3967c,
  dark: 0x5c5044,
  brick: 0x9a5f48,
};
export const SECTOR_LINE = 0x5b665d;
export const SECTOR_LABEL = INK;
/** Territory: each enemy-held sector washed in its holder's side color (`SIDE_TINT`, so a
 * red wash means red dots) at this opacity; own ground has none. The taker's color over a
 * sector, up to this opacity at full capture progress; on contested own ground it pulses
 * from at least `CONTESTED_ALPHA`. A sector that changed hands flashes up to this opacity. */
export const WASH_ALPHA = 0.18;
export const CAPTURE_ALPHA = 0.3;
export const CONTESTED_ALPHA = 0.08;
export const SECTOR_FLASH_ALPHA = 0.45;
/** The front line: borders between sectors different sides hold. */
export const FRONT_LINE = INK;
/** A rally point flag's pole. */
export const FLAG_POLE = INK;
/** Agent dots by side (defender, attacker), and the selected squad's. */
export const SIDE_TINT = [0x1f5fd1, 0xc8231d] as const;
export const SELECTED_TINT = [0x0a2f7a, 0x6e0d08] as const;
/** Map symbols when zoomed out, by side (defender, attacker): the frame's fill and its edge
 * and mark (the design canvas's), and a selected squad's darker ones; the count beside. */
export const SYMBOL_FILL = [0xdce7fb, 0xf9dcd9] as const;
export const SYMBOL_EDGE = SIDE_TINT;
export const SYMBOL_SELECTED_FILL = [0x9fbbee, 0xeba6a1] as const;
export const SYMBOL_SELECTED_EDGE = SELECTED_TINT;
/** How a dot's state changes its side color (moved `amount` toward `toward`) and size. */
export const DOT_STATE: Record<Visual, { toward: number; amount: number; scale: number }> = {
  steady: { toward: 0x000000, amount: 0, scale: 1 },
  suppressed: { toward: 0x000000, amount: 0.3, scale: 1 },
  pinned: { toward: 0x000000, amount: 0.55, scale: 0.75 },
  routing: { toward: 0xffffff, amount: 0.45, scale: 1 },
};
/** The silhouette above an MG, AT, assault or engineer soldier's dot: ink, whatever his
 * side or state (his dot shows those). */
export const MARKER = INK;
/** A destroyed vehicle's wreck (defender, attacker): its greys tinted toward its side's
 * color, muted, so whose it was still reads. */
export const WRECK_TINT = [0x9fb2d8, 0xd8a29e] as const;
/** A building's outline in its holder's side color (defender, attacker). */
export const HOLDER_TINT = SIDE_TINT;
/** The selected squad's ring, and the line to its order's target. */
export const SELECTION = INK;
export const ORDER_LINE = 0xa86f00;
/** Hidden ground in the fog: a dark veil (color, opacity). */
export const FOG = 0x2c333b;
export const FOG_ALPHA = 0.38;
/** Tracers and projectiles, the same white for both sides. */
export const TRACER = 0xffffff;
/** A hit's flash, a miss's puff, a blast's ring, a dead soldier's mark. A bullet's hit
 * flashes pale, so it doesn't read as a burst; a shell's or rocket's flashes orange. */
export const BULLET_FLASH = 0xfff6d0;
export const HIT_FLASH = 0xf0a020;
export const MISS_PUFF = 0x8f887a;
export const BLAST = 0xf08a1c;
/** A shell's or mine's blast beyond its ring (`effects.ts`): the flash at its heart, the
 * dust and smoke it throws up, and the scorched ground it leaves. */
export const BLAST_CORE = 0xfff1b0;
export const BLAST_SMOKE = 0x4a443c;
export const SCORCH = 0x2a241c;
/** A gun's smoke as it fires. */
export const GUN_SMOKE = 0xc9c3b6;
export const DEATH_MARK = 0x1a1612;
/** A squad's sight and weapon range rings (`ReachLayer`), and how strongly the ground its
 * weapons cover is tinted. */
export const SIGHT_RING = 0x1f5fd1;
export const RANGE_RING = 0xc46a00;
export const REACH_FILL_ALPHA = 0.1;
/** Into the air (plan M19): an AA squad's reach and an air search radar's range, both sky
 * blue (the radar's dashed); and while an air ability is aimed, the known enemy AA along its
 * way in and the stretches of it they cover. */
export const AIR_RING = 0x2f9bd6;
export const AIR_THREAT = 0xd0241a;
/** Zones by side (defender, attacker): outline and fill (the selected one brighter). */
export const ZONE_TINT = SIDE_TINT;
export const ZONE_FILL_ALPHA = 0.12;
export const ZONE_SELECTED_ALPHA = 0.28;
export const ZONE_LABEL = INK;
/** Structures: sandbags, a roadblock (with stripes), a trench (dug earth, its rims), a
 * minefield's dots. */
export const SANDBAGS = 0x9a7b4f;
export const SANDBAGS_EDGE = 0x5e4a2c;
export const ROADBLOCK = 0x2c2c2a;
export const ROADBLOCK_STRIPE = 0xd8c040;
export const MINES = 0xd05a44;
/** An anti-tank field's mines: amber, apart from the red anti-personnel ones. */
export const AT_MINES = 0xe0a030;
export const TRENCH = 0x3b2f22;
export const TRENCH_RIM = 0xa48b62;
/** Dragon's teeth: pale concrete blocks with a dark edge; barbed wire: a dark grey coil. */
export const TEETH = 0xc9c6bd;
export const TEETH_EDGE = 0x5c5a54;
export const WIRE = 0x3e3e3c;
/** An ability's building (plan M15, `AssetLayer`): the ground it stands on, in the map's own
 * colors (a gun's pit inside its ring of sandbags, a drone station's concrete pad and its
 * landing ring), under the gun or vehicle in its side's color as the units are drawn; a site
 * engineers are building; its reload ring; its ammo pips (full and spent). */
export const GUN_PIT = 0x8c7a5c;
export const PAD = 0xc9c5b8;
export const PAD_EDGE = 0x8a867a;
export const PAD_MARK = 0xf4f1e6;
/** A camouflage net over a tent. */
export const NET = 0x7f8a62;
export const NET_EDGE = 0x57603f;
export const RELOAD_RING = 0xe8b440;
export const AMMO_FULL = 0x2a2a26;
export const AMMO_SPENT = 0xd8d2bc;
/** Aiming an ability from buildings: a gun's reach, a building that could fire (and one
 * that can't), a plane's way in, and the air entries. */
export const AIM_RANGE = 0x2a7a3a;
export const AIM_READY = 0x2a7a3a;
export const AIM_WAITING = 0xc46a00;
export const AIM_PATH = 0x1f5fa8;
export const AIR_ENTRY = 0x1f5fa8;
/** Where engineers are still building: the outline of what's to come. */
export const SITE = 0xe8dcc0;
/** Engineers at work: how far the cell they dig has come, on a dark track. */
export const BUILD_BAR = 0xe8b440;
export const BUILD_BAR_BACK = 0x22201c;
/** A tool's shape: where it would go, and where it can't. */
export const PREVIEW_OK = 0x2a7a3a;
export const PREVIEW_BLOCKED = 0xd0241a;
/** Outside the deployment area in prep: a dark veil (color, opacity). */
export const DEPLOY_DIM = 0x2c333b;
export const DEPLOY_DIM_ALPHA = 0.42;
/** The attacker's entry points in prep. */
export const ENTRY_ARROW = SIDE_TINT[1];
/** The enemy commander's plan (the massing ring and the push's arrow): in the attacker's
 * color, so it reads as "theirs"; the reserve's arrow in a lighter red. */
export const INTEL = SIDE_TINT[1];
export const INTEL_RESERVE = 0xe07a6a;
/** Abilities in flight: the warning circle or corridor in the caster's side color (defender,
 * attacker); its fill once landing; a reveal's thin circle. */
export const STRIKE_TINT = SIDE_TINT;
export const STRIKE_FILL_ALPHA = 0.12;
export const REVEAL_ALPHA = 0.7;
/** What comes down and flies over (`flights.ts`): a shell or bomb (body and streak, its
 * size in screen px), a plane and a drone (length in screen px, their side's mark on the
 * wings), and the shadow under each. */
export const SHELL = 0x2a2622;
export const SHELL_STREAK = 0xfff4d6;
export const SHELL_PX = { length: 6, width: 2, streak: 14, shadow: 3 } as const;
export const AIRCRAFT = 0x3d434a;
export const AIRCRAFT_SHADOW = 0x000000;
export const AIRCRAFT_SHADOW_ALPHA = 0.28;
/** The shadow's offset from what casts it, screen px. */
export const AIRCRAFT_SHADOW_PX = { x: 7, y: 9 } as const;
export const PLANE_PX = 34;
export const DRONE_PX = 20;
/** The intel marks, screen px: the massing ring (radius to its line's middle) and its line;
 * a push's block arrow (shaft and head long), the same as the approaches in prep, starting
 * where the ring was. */
export const INTEL_RING_PX = 15;
export const INTEL_LINE_PX = 3;
export const INTEL_ARROW_PX = 9;
export const INTEL_ARROW_HEAD_PX = 24;

/** The debrief: the player's squads that broke or were destroyed, and the sectors lost. */
export const DEBRIEF_MARK = INK;
export const DEBRIEF_LOSS = 0xd0241a;
/** The objective: the sectors to keep, and the bridges to blow (their wiring). */
export const KEEP_LINE = 0xa86f00;
export const WIRE_RING = 0xa86f00;
/** The enemy's approaches in prep: solid, in the UI's attacker red; the road's name in
 * ink. */
export const APPROACH = 0xc8231d;
export const APPROACH_LABEL = 0x16201a;
export const APPROACH_HALO = 0xf4f6f1;
