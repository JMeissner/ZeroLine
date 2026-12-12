import { describe, expect, it } from 'vitest';
import type { CatalogStructure, CatalogUnit, CatalogWeapon } from '../bridge/protocol';
import { priceText, structureCard, unitCard } from './cardText';

const MG: CatalogUnit = {
  id: 'mg_team',
  name: 'MG team',
  squadSize: 4,
  radius: 0.4,
  movement: 0,
  health: 100,
  armor: 0,
  sight: 150,
  weapon: 0,
  garrison: true,
  wires: false,
  builds: false,
  mobility: { kind: 'mobile' },
  crew: { kind: 'all' },
  cost: 120,
  recruitCooldown: 10,
  speed: 1.2,
  nerve: 1,
  role: 'Pins infantry at long range.',
  strong: ['Infantry', 'Long range'],
  weak: ['Armor', 'Assault squads'],
};
const GUN: CatalogWeapon = { id: 'mg', name: 'Machine gun', range: 150, look: 'bullet', damage: 50, interval: 0.25, penetration: 0, calibre: 'small', suppression: 0.2, picks: 'nearest', trajectory: { kind: 'direct' }, setUp: 0 };
const SANDBAGS: CatalogStructure = {
  id: 'sandbags',
  name: 'Sandbag position',
  cost: 5,
  shape: { kind: 'line', length: { min: 2, default: 4, max: 30 } },
  effect: { kind: 'ground', hp: 100 },
  on: ['open', 'road'],
  role: 'Cover for soldiers behind it.',
};
const MINES: CatalogStructure = {
  id: 'minefield',
  name: 'Minefield',
  cost: 80,
  shape: { kind: 'fixed', width: 8, height: 8 },
  effect: { kind: 'mines', charges: 8, triggeredBy: [0, 1] },
  on: ['open'],
  role: 'Hidden mines.',
};

const stat = (card: { stats: { label: string; value: string }[] }, label: string) => card.stats.find((s) => s.label === label)?.value;

describe('the prep card', () => {
  it('gives a unit its words and its weapon’s numbers', () => {
    const card = unitCard(MG, GUN);
    expect(card.role).toBe('Pins infantry at long range.');
    expect(card.strong).toEqual(['Infantry', 'Long range']);
    expect(card.weak).toEqual(['Armor', 'Assault squads']);
    expect(stat(card, 'Squad')).toBe('4 soldiers');
    expect(stat(card, 'Range')).toBe('150 m');
    expect(stat(unitCard({ ...MG, speed: 1.399999976158142 }, GUN), 'Speed')).toBe('1.4 m/s');
    expect(stat(card, 'Fires')).toBe('every 0.25 s');
    expect(stat(card, 'Hurts armor')).toBe('No');
    expect(stat(card, 'Suppression')).toBe('High');
    expect(stat(card, 'Nerve')).toBe('Steady');
  });

  it('counts an armored unit’s vehicles', () => {
    expect(stat(unitCard({ ...MG, armor: 1, squadSize: 2, nerve: 2 }, undefined), 'Squad')).toBe('2 vehicles');
    expect(stat(unitCard({ ...MG, nerve: 0.8 }, GUN), 'Nerve')).toBe('Shaky');
  });

  it('prices a line per cell and a piece whole, in meters', () => {
    expect(priceText(SANDBAGS, 2)).toBe('5/2 m');
    expect(priceText(MINES, 2)).toBe('80');
    const line = structureCard(SANDBAGS, 2);
    expect(stat(line, 'Cost')).toBe('5 per 2 m');
    expect(stat(line, 'Length')).toBe('4 m to 60 m');
    expect(stat(line, 'Toughness')).toBe('100 hp per 8 m');
    const field = structureCard(MINES, 2);
    expect(stat(field, 'Size')).toBe('16 m × 16 m');
    expect(stat(field, 'Mines')).toBe('8');
  });

  it('says who sets a field off, and whether engineers can lay it in the assault', () => {
    const classes = [
      { id: 'foot', name: 'On foot' },
      { id: 'vehicle', name: 'Vehicle' },
    ];
    expect(stat(structureCard(MINES, 2, classes), 'Set off by')).toBe('Anyone');
    expect(stat(structureCard(MINES, 2, classes), 'Engineers')).toBeUndefined();
    const at: CatalogStructure = { ...MINES, id: 'at_mines', effect: { kind: 'mines', charges: 3, triggeredBy: [1] }, work: 15 };
    expect(stat(structureCard(at, 2, classes), 'Set off by')).toBe('Vehicle only');
    expect(stat(structureCard(at, 2, classes), 'Engineers')).toBe('Can build it in the assault');
  });

  it('tells a sniper needs spotters, and a tank how heavy it is and that its shells burst', () => {
    const rifle: CatalogWeapon = { ...GUN, id: 'sniper_rifle', range: 300, picks: 'valuable' };
    const sniper = unitCard({ ...MG, id: 'sniper_team', sight: 140 }, rifle);
    expect(stat(sniper, 'Spotters')).toBe('Needs others to see past 140 m');
    expect(stat(sniper, 'Picks')).toBe('Most valuable squad first');
    expect(stat(unitCard(MG, GUN), 'Spotters')).toBeUndefined();
    const gun: CatalogWeapon = { ...GUN, penetration: 2, blast: { radius: 4, damage: 70, suppression: 0.6, scatter: 10 } };
    const tank = unitCard({ ...MG, armor: 2, squadSize: 1 }, gun);
    expect(stat(tank, 'Armor')).toBe('Heavy');
    expect(stat(tank, 'Hurts armor')).toBe('Yes');
    expect(stat(tank, 'Shells burst')).toBe('4 m around');
    expect(stat(unitCard({ ...MG, armor: 1 }, { ...GUN, penetration: 1 }), 'Hurts armor')).toBe('Light only');
  });

  it('tells a mortar team it lobs one gun over cover, and an AT gun that it never moves', () => {
    const tube: CatalogWeapon = {
      ...GUN,
      id: 'mortar',
      range: 300,
      damage: 0,
      suppression: 0,
      interval: 4,
      look: 'lob',
      blast: { radius: 6, damage: 80, suppression: 0.7, scatter: 15 },
      trajectory: { kind: 'arc', minRange: 40, flight: 4 },
      setUp: 8,
    };
    const mortar = unitCard({ ...MG, id: 'mortar_team', squadSize: 3, sight: 120, crew: { kind: 'served', guns: 1 } }, tube);
    expect(stat(mortar, 'Squad')).toBe('1 gun, crew of 3');
    expect(stat(mortar, 'Range')).toBe('40 m to 300 m');
    expect(stat(mortar, 'Damage')).toBe('80 per shell');
    expect(stat(mortar, 'Shells land')).toBe('4 s after firing');
    expect(stat(mortar, 'Sets up')).toBe('8 s before it fires');
    expect(stat(mortar, 'Fewer crew')).toBe('Fires slower');
    expect(stat(mortar, 'Suppression')).toBeUndefined();
    expect(stat(mortar, 'Spotters')).toBe('Needs others to see past 120 m');
    const gun = unitCard({ ...MG, id: 'at_gun', squadSize: 1, mobility: { kind: 'emplaced', arc: 60, shield: 0.6 } }, { ...GUN, penetration: 2 });
    expect(stat(gun, 'Squad')).toBe('1 gun');
    expect(stat(gun, 'Speed')).toBe('Never moves once placed');
    expect(stat(gun, 'Aims')).toBe('Only 60° ahead');
    expect(stat(gun, 'Shield')).toBe('Covers it from the front');
  });
});
