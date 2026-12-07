// The prep card of a unit or structure for sale: what it's for, its numbers, what it beats
// and what beats it. Pure: catalog in, words out.
import type { CatalogClass, CatalogStructure, CatalogUnit, CatalogWeapon } from '../bridge/protocol';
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

/** Armor 1 is an APC's (an autocannon or an AT launcher hurts it), 2 a tank's (only AT). */
function armorText(armor: number): string {
  if (armor <= 0) return 'None';
  return armor === 1 ? 'Light' : 'Heavy';
}

function hurtsArmorText(penetration: number): string {
  if (penetration <= 0) return 'No';
  return penetration === 1 ? 'Light only' : 'Yes';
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
    { label: 'Armor', value: armorText(unit.armor) },
  ];
  if (weapon) {
    stats.push(
      { label: 'Weapon', value: weapon.name },
      { label: 'Range', value: meters(weapon.range) },
      { label: 'Damage', value: `${Math.round(weapon.damage)} per hit` },
      { label: 'Fires', value: `every ${seconds(weapon.interval)}` },
      { label: 'Hurts armor', value: hurtsArmorText(weapon.penetration) },
      { label: 'Suppression', value: suppressionText(weapon) },
    );
    if (weapon.blast) stats.push({ label: 'Shells burst', value: `${meters(weapon.blast.radius)} around` });
    if (weapon.picks === 'valuable') stats.push({ label: 'Picks', value: 'Most valuable squad first' });
  }
  stats.push({ label: 'Sight', value: meters(unit.sight) });
  if (weapon && weapon.range > unit.sight) stats.push({ label: 'Spotters', value: `Needs others to see past ${meters(unit.sight)}` });
  stats.push({ label: 'Nerve', value: nerveText(unit.nerve) });
  return { role: unit.role, stats, strong: unit.strong, weak: unit.weak };
}

/** A structure's price as the palette shows it: a piece's, or a line's per cell. */
export function priceText(def: CatalogStructure, cellSize: number): string {
  return def.shape.kind === 'line' ? `${def.cost}/${meters(cellSize)}` : String(def.cost);
}

/** Who sets a minefield's mines off, by movement class: anyone, or only some. */
function triggerText(triggeredBy: readonly number[], classes: readonly CatalogClass[]): string {
  if (classes.length === 0 || classes.every((_, i) => triggeredBy.includes(i))) return 'Anyone';
  return `${triggeredBy.map((i) => classes[i]?.name ?? '?').join(' and ')} only`;
}

export function structureCard(def: CatalogStructure, cellSize: number, classes: readonly CatalogClass[] = []): CardView {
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
    stats.push({ label: 'Mines', value: String(effect.charges) }, { label: 'Set off by', value: triggerText(effect.triggeredBy, classes) });
  }
  if (def.work !== undefined) stats.push({ label: 'Engineers', value: 'Can build it in the assault' });
  stats.push({ label: 'Goes on', value: def.on.join(', ') });
  return { role: def.role, stats, strong: [], weak: [] };
}
