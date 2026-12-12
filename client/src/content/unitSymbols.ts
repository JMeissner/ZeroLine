// NATO-style unit symbols (APP-6 / MIL-STD-2525D land units), one table for the UI and the
// battlefield: a frame (a rectangle for your units, a diamond for the enemy's, as the design
// canvas has them) and each unit's mark inside, as SVG path data in a 24 × 16 box.
//
// The marks follow MIL-STD-2525D's land unit icons as milsymbol draws them
// (github.com/spatialillusions/milsymbol, src/iconparts/ground.js), mapped from its friendly
// frame (x 25–175, y 50–150) onto ours (x 1–23, y 1–15):
// - infantry: the frame's diagonals (`GR.IC.FF.INFANTRY`);
// - armour: the oval x 50–150, y 80–120 (`GR.IC.ARMOUR`); mechanized infantry is the
//   short cross inside it (`GR.IC.COMBINED ARMS`);
// - anti-armour: the inverted V from the bottom corners to the top (`GR.IC.FF.ANTITANK/ANTIARMOUR`);
// - engineer: the bracket with its stem (`GR.IC.ENGINEER`);
// - heavy (weapons): sector 2's "H" at the bottom (`GR.M2.HEAVY`), on the infantry cross.
// APP-6 has no assault infantry: ours keeps the cross with a bar on top. Its sniper is a
// text modifier; ours is the cross with a small reticle on top. A tank is plain armour.
// - mortar: the upward arrow on a small ring (`GR.IC.MORTAR`);
// - anti-armour gun: the anti-armour V over a towed gun's two wheels (APP-6 draws a towed
//   weapon with wheels under its icon).
// - militia: the infantry cross with an "M" at the bottom (APP-6 has no militia icon).
// - forward observer: the infantry cross with the observation post's triangle on top.
// - Humvee: motorized infantry, the cross with an upright line through it
//   (`GR.IC.FF.INFANTRY MOTORIZED`).
// - rocket truck: the rocket's upward arrow over a wheeled vehicle's two wheels.
// - air defense (plan M18): the dome over the frame's bottom (`GR.IC.AIR DEFENSE`), with a
//   missile's upward arrow (the AA team, the SAM carrier) or a gun's barrel (the Flak tank,
//   the AA gun) above it; a tracked vehicle's oval in the dome (the Flak tank, the SAM
//   carrier), a towed gun's two wheels (the AA gun, and the SAM battery's missile on its
//   trailer, plan M19).
// The ability buildings (`ASSET_MARKS`), filled marks from the same icon set:
// - artillery gun: field artillery's solid dot (`GR.IC.FIELD ARTILLERY`);
// - drone station: the unmanned aerial vehicle's chevron (`GR.IC.UNMANNED AERIAL VEHICLE`);
// - air control post: fixed-wing aviation's bow tie (`GR.IC.AVIATION FIXED WING`).
// - observation post: the observation post's triangle (`GR.IC.OBSERVATION POST`), filled.
// - air search radar (plan M19): radar's dish with its zig-zag beam (`GR.IC.RADAR`), filled.
// - helipad (plan M22): rotary-wing aviation's bow tie, its ends cut straight
//   (`GR.IC.AVIATION ROTARY WING`), over a pad's line.
// - command post (plan M24): a flag; below the frame, the staff that marks a headquarters
//   (`HQ_STAFF`, APP-6's headquarters staff indicator).
// Above the frame, the echelon (`ECHELON_MARKS`): dots for a squad, section and platoon, bars
// for a company and battalion, as APP-6 draws them.
import type { CatalogClass, CatalogUnit } from '../bridge/protocol';

/** The box every symbol is drawn in, in px at size 1. */
export const SYMBOL_BOX = { width: 24, height: 16 } as const;

/** The frames: own units in a rectangle, the enemy's in a diamond. */
export const FRAME = {
  own: 'M1 1H23V15H1Z',
  enemy: 'M12 0.8L23 8L12 15.2L1 8Z',
} as const;

/** Where a mark sits in the enemy's diamond: moved and scaled into its middle. */
export const ENEMY_MARK = { x: 6.6, y: 4.4, scale: 0.45 } as const;

const INFANTRY = 'M1 1L23 15M23 1L1 15';
const ARMOUR = 'M15.67 5.2C19.33 5.2 19.33 10.8 15.67 10.8H8.33C4.67 10.8 4.67 5.2 8.33 5.2Z';
const HEAVY = 'M10.5 11.4V14.2M13.5 11.4V14.2M10.5 12.8H13.5';
const DOME = 'M1 15C1 8.5 23 8.5 23 15';
const MISSILE = 'M12 9V2.6M10.2 4.4L12 2.6L13.8 4.4';
const BARREL = 'M12 9V2.6M10.8 2.6H13.2';
const TRACKED = 'M9.2 11.6H14.8C16.3 11.6 16.3 13.8 14.8 13.8H9.2C7.7 13.8 7.7 11.6 9.2 11.6Z';
const WHEELS = 'M10 13A1 1 0 1 1 8 13A1 1 0 1 1 10 13M16 13A1 1 0 1 1 14 13A1 1 0 1 1 16 13';

/** Each unit's mark, by unit id. Every unit in `content/units.json` has one. */
export const UNIT_MARKS: Readonly<Record<string, string>> = {
  rifle_squad: INFANTRY,
  assault_squad: `${INFANTRY}M9 3h6`,
  mg_team: `${INFANTRY}${HEAVY}`,
  at_team: 'M1 15L12 1.3L23 15',
  engineers: 'M6.13 10.52V5.62H16.87V10.52M12 5.62V9.4',
  apc: `M7.6 5.2L16.4 10.8M16.4 5.2L7.6 10.8${ARMOUR}`,
  sniper_team: `${INFANTRY}M9.5 3.5h5M12 1.5v4`,
  tank: ARMOUR,
  mortar_team: 'M12 2.5V10.5M9.5 5L12 2.5L14.5 5M13.5 12A1.5 1.5 0 1 1 10.5 12A1.5 1.5 0 1 1 13.5 12',
  at_gun: 'M1 15L12 1.3L23 15M10 13A1 1 0 1 1 8 13A1 1 0 1 1 10 13M16 13A1 1 0 1 1 14 13A1 1 0 1 1 16 13',
  militia: `${INFANTRY}M9.5 14.2V11L12 13L14.5 11V14.2`,
  forward_observer: `${INFANTRY}M9.5 6L12 2.2L14.5 6Z`,
  humvee: `${INFANTRY}M12 1V15`,
  rocket_truck: 'M12 2.5V10.5M9.5 5L12 2.5L14.5 5M10 13A1 1 0 1 1 8 13A1 1 0 1 1 10 13M16 13A1 1 0 1 1 14 13A1 1 0 1 1 16 13',
  aa_team: `${DOME}${MISSILE}`,
  flak_tank: `${DOME}${BARREL}${TRACKED}`,
  sam_carrier: `${DOME}${MISSILE}${TRACKED}`,
  aa_gun: `${DOME}${BARREL}${WHEELS}`,
  sam_battery: `${DOME}${MISSILE}${WHEELS}`,
};

/** Each ability building's mark, by structure id: filled, not stroked. */
export const ASSET_MARKS: Readonly<Record<string, string>> = {
  artillery_gun: 'M14.2 8A2.2 2.2 0 1 1 9.8 8A2.2 2.2 0 1 1 14.2 8Z',
  drone_station: 'M6.13 5.76L12 8.56L17.87 5.76V6.88L12 10.38L6.13 6.88Z',
  air_control_post: 'M6.13 5.9L12 8L17.87 5.9V10.1L12 8L6.13 10.1Z',
  observation_post: 'M12 3.6L16.2 11.4H7.8Z',
  air_search_radar: 'M7 5.2A6.2 6.2 0 0 0 14.6 12.8L10.8 9Z M10.4 8.6L14.2 6.4L13.6 7.9L17.4 5.6L15.1 8.6L15.6 7.3Z',
  helipad: 'M6.13 4.6L11 6.9H13L17.87 4.6V9.4L13 7.1H11L6.13 9.4Z M7.6 11H16.4V12.2H7.6Z',
  command_post: 'M8.2 3.4H9.4V12.6H8.2Z M9.4 3.4H16.6L14.9 5.7L16.6 8H9.4Z',
};

/** The buildings that are a headquarters: a staff hangs from the frame's lower left corner,
 * this far below the box, in its units. */
export const HEADQUARTERS: ReadonlySet<string> = new Set(['command_post']);
export const HQ_STAFF = 9;

/** APP-6's echelons (field B) that a map symbol can stand for: how many squads it groups. */
export type Echelon = 'squad' | 'section' | 'platoon' | 'company' | 'battalion';

/** How far the echelon marks reach above the box, in its units. */
export const ECHELON_TOP = 5.2;

/** `n` filled dots, centered above the frame. */
function dots(n: number): string {
  const r = 1.7;
  const y = -2.9;
  return Array.from({ length: n }, (_, i) => {
    const x = round(12 + (i - (n - 1) / 2) * 4.4);
    return `M${round(x + r)} ${y}A${r} ${r} 0 1 1 ${round(x - r)} ${y}A${r} ${r} 0 1 1 ${round(x + r)} ${y}Z`;
  }).join('');
}

/** `n` upright bars, centered above the frame, filled. */
function bars(n: number): string {
  const half = 0.8;
  return Array.from({ length: n }, (_, i) => {
    const x = 12 + (i - (n - 1) / 2) * 3.4;
    return `M${round(x - half)} ${-ECHELON_TOP}H${round(x + half)}V-0.6H${round(x - half)}Z`;
  }).join('');
}

function round(v: number): number {
  return Math.round(v * 100) / 100;
}

/** The echelon marks that sit above the frame (APP-6 field B), filled, in the symbol's box:
 * y below 0 is above it, up to `ECHELON_TOP`. A squad is one dot, a section two, a platoon
 * three; a company is a bar, a battalion two. */
export const ECHELON_MARKS: Readonly<Record<Echelon, string>> = {
  squad: dots(1),
  section: dots(2),
  platoon: dots(3),
  company: bars(1),
  battalion: bars(2),
};

export type Movement = 'foot' | 'vehicle';

/** A unit's mark: its own, or for one not in the table, the cross on foot and the oval
 * for a vehicle. */
export function markOf(unitId: string | undefined, movement: Movement): string {
  return (unitId !== undefined && UNIT_MARKS[unitId]) || (movement === 'vehicle' ? ARMOUR : INFANTRY);
}

/** How a catalog unit moves, by its movement class's id. */
export function movementOf(unit: CatalogUnit | undefined, classes: readonly CatalogClass[]): Movement {
  return unit !== undefined && classes[unit.movement]?.id === 'vehicle' ? 'vehicle' : 'foot';
}
