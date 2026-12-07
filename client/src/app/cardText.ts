// The prep card of a unit or structure for sale: what it's for, its numbers, what it beats
// and what beats it. Pure: catalog in, words out.
import type { CatalogStructure, CatalogUnit, CatalogWeapon } from '../bridge/protocol';
import type { CardView } from '../state/store';
import { cheapest } from '../tools/structures';

/** Suppression a weapon adds per second, from which it counts as medium and high. */
const SUPPRESSION_MEDIUM = 0.05;
const SUPPRESSION_HIGH = 0.2;
/** Nerve under this is shaky, over the other brave. */
const NERVE_SHAKY = 0.9;
const NERVE_BRAVE = 1.1;

const meters = (m: number) => `${Math.round(m)} m`;
const seconds = (s: number) => `${Number(s.toFixed(2))} s`;
/** One decimal: the sim's numbers are f32, so 1.4 arrives as 1.3999999761. */
const decimal = (v: number) => String(Number(v.toFixed(1)));

function suppressionText(weapon: CatalogWeapon): string {
  const perSecond = weapon.interval > 0 ? weapon.suppression / weapon.interval : weapon.suppression;
  if (perSecond >= SUPPRESSION_HIGH) return 'High';
  return perSecond >= SUPPRESSION_MEDIUM ? 'Medium' : 'Low';
}

function nerveText(nerve: number): string {
  if (nerve < NERVE_SHAKY) return 'Shaky';
  return nerve > NERVE_BRAVE ? 'Brave' : 'Steady';
}

export function unitCard(unit: CatalogUnit, weapon: CatalogWeapon | undefined): CardView {
  const armored = unit.armor > 0;
  const stats = [
    { label: 'Squad', value: `${unit.squadSize} ${armored ? 'vehicles' : 'soldiers'}` },
    { label: 'Cost', value: String(unit.cost) },
    { label: 'Speed', value: `${decimal(unit.speed)} m/s` },
    { label: 'Armor', value: armored ? 'Armored' : 'None' },
  ];
  if (weapon) {
    stats.push(
      { label: 'Weapon', value: weapon.name },
      { label: 'Range', value: meters(weapon.range) },
      { label: 'Damage', value: `${Math.round(weapon.damage)} per hit` },
      { label: 'Fires', value: `every ${seconds(weapon.interval)}` },
      { label: 'Hurts armor', value: weapon.penetration > 0 ? 'Yes' : 'No' },
      { label: 'Suppression', value: suppressionText(weapon) },
    );
  }
  stats.push({ label: 'Sight', value: meters(unit.sight) }, { label: 'Nerve', value: nerveText(unit.nerve) });
  return { role: unit.role, stats, strong: unit.strong, weak: unit.weak };
}

/** A structure's price as the palette shows it: a piece's, or a line's per cell. */
export function priceText(def: CatalogStructure, cellSize: number): string {
  return def.shape.kind === 'line' ? `${def.cost}/${meters(cellSize)}` : String(def.cost);
}

export function structureCard(def: CatalogStructure, cellSize: number): CardView {
  const shape = def.shape;
  const stats =
    shape.kind === 'line'
      ? [
          { label: 'Cost', value: `${def.cost} per ${meters(cellSize)}` },
          { label: 'Length', value: `${meters(shape.length.min * cellSize)} to ${meters(shape.length.max * cellSize)}` },
        ]
      : [
          { label: 'Cost', value: String(cheapest(def)) },
          { label: 'Size', value: `${meters(shape.width * cellSize)} × ${meters(shape.height * cellSize)}` },
        ];
  const effect = def.effect;
  if (effect.kind === 'ground') {
    const piece = shape.kind === 'line' ? ` per ${meters(shape.length.default * cellSize)}` : '';
    stats.push({ label: 'Toughness', value: `${Math.round(effect.hp)} hp${piece}` });
    if (effect.channel) stats.push({ label: 'Shell in it', value: `runs ${meters(effect.channel.reach)}, a turn of ${Math.round(effect.channel.turn)}° stops it` });
  } else {
    stats.push({ label: 'Mines', value: String(effect.charges) });
  }
  stats.push({ label: 'Goes on', value: def.on.join(', ') });
  return { role: def.role, stats, strong: [], weak: [] };
}
