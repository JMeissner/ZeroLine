// How each unit is drawn, decided by the client from the unit's id (content doesn't say).
// Foot troops are dots; every infantry type but the rifle squad carries a small silhouette
// of its weapon or tool above its dot; a vehicle is a hull turned by its heading with a
// turret turned by its bearing. A unit not in the table is a plain dot. Pure, so it's
// tested without Pixi.
import type { CatalogUnit } from '../bridge/protocol';
import type { SquadView } from '../bridge/snapshot';

/** The silhouette above a dot: an MG on its bipod, a launcher tube, a submachine gun, a
 * spade, a scoped rifle. */
export type Marker = 'mg' | 'launcher' | 'smg' | 'spade' | 'scope';

/** A hull, `2 × radius` long and `width` × that wide: a plain rounded box (the APC), or a
 * body with a chamfered nose and an engine deck at the back (the tank). The placeholder art
 * is generated; real art later is an image and a changed entry here. */
export type HullLook = { kind: 'box' | 'chamfered'; width: number };

/** A turret on the hull: round (`ring`, the APC's) or an angular wedge with a hatch and a
 * gun with a fume extractor (`wedge`, a tank's); its pivot `pivot` × the hull's length
 * ahead of the hull's middle (negative: behind), `size` × the hull's width across, and its
 * barrel `barrel` turret radii long. */
export type TurretLook = { shape: 'ring' | 'wedge'; pivot: number; size: number; barrel: number };

export type UnitLook =
  | { kind: 'dot' }
  | { kind: 'marked'; marker: Marker }
  | { kind: 'vehicle'; hull: HullLook; turret: TurretLook | undefined };

export const PLAIN: UnitLook = { kind: 'dot' };

const UNIT_LOOKS: Readonly<Record<string, UnitLook>> = {
  mg_team: { kind: 'marked', marker: 'mg' },
  at_team: { kind: 'marked', marker: 'launcher' },
  assault_squad: { kind: 'marked', marker: 'smg' },
  engineers: { kind: 'marked', marker: 'spade' },
  sniper_team: { kind: 'marked', marker: 'scope' },
  apc: { kind: 'vehicle', hull: { kind: 'box', width: 0.6 }, turret: { shape: 'ring', pivot: -0.08, size: 0.62, barrel: 2.2 } },
  tank: { kind: 'vehicle', hull: { kind: 'chamfered', width: 0.66 }, turret: { shape: 'wedge', pivot: 0.02, size: 0.62, barrel: 4.6 } },
};

/** The look of a unit by its id: a plain dot for one not in the table. */
export function lookOf(unitId: string | undefined): UnitLook {
  return (unitId !== undefined && UNIT_LOOKS[unitId]) || PLAIN;
}

/** How one squad's agents are drawn: its unit's look and body radius (m). */
export type Body = { look: UnitLook; radius: number };

/** Squad slot (the low 16 bits of its ref's index, as in an agent's style) → its body. */
export function bodiesBySlot(squads: readonly SquadView[], units: readonly CatalogUnit[]): Map<number, Body> {
  const out = new Map<number, Body>();
  for (const squad of squads) {
    const unit = units[squad.unit];
    out.set(squad.ref.index & 0xffff, { look: lookOf(unit?.id), radius: unit?.radius ?? 0 });
  }
  return out;
}
