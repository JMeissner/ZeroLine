// The objective in words, from the catalog and the map's names: for the mission cards, the
// briefing and the objective panel. Hand-written, short.
import type { Catalog, CatalogObjective, MapDef, MissionSetup } from '../bridge/protocol';
import type { BriefingView, Holder, MapPicture, MissionCard, MissionId } from '../state/store';
import { count, countdownText } from '../ui/format';
import type { MenuMission } from './menu';

/** `West road`, `West road and Church hill`, `A, B and C`. */
export function listText(names: readonly string[]): string {
  if (names.length <= 1) return names[0] ?? '';
  return `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
}

function sectorNames(objective: CatalogObjective, map: MapDef): string[] {
  return objective.keep.map((i) => map.sectors[i]?.name ?? `sector ${i}`);
}

function bridgeNames(objective: CatalogObjective, map: MapDef): string[] {
  return objective.bridges.map((i) => map.destructibles[i]?.name ?? `bridge ${i}`);
}

/** The objective in one line: `Hold West road and Church hill for 10:00` / `Blow North
 * bridge, Town bridge and Mill bridge by 10:00. Keep West road and Church hill.` */
export function objectiveText(objective: CatalogObjective, map: MapDef): string {
  return objectiveLine(objective.kind, sectorNames(objective, map), bridgeNames(objective, map), objective.seconds);
}

/** The objective panel's line, without the clock: `Hold West road and Church hill` / `Blow
 * North bridge, Town bridge and Mill bridge`. */
export function objectivePanelText(objective: CatalogObjective, map: MapDef): string {
  if (objective.kind === 'demolish') return `Blow ${listText(bridgeNames(objective, map))}`;
  return `Hold ${listText(sectorNames(objective, map))}`;
}

/** The objective in one line, from names: as `objectiveText`. */
function objectiveLine(kind: string, keep: readonly string[], bridges: readonly string[], seconds: number): string {
  const clock = countdownText(seconds);
  if (kind === 'demolish') return `Blow ${listText(bridges)} by ${clock}. Keep ${listText(keep)}.`;
  return `Hold ${listText(keep)} for ${clock}`;
}

/** The objective in one line, from a setup file: as `objectiveText`. */
export function setupObjectiveText(setup: MissionSetup): string {
  const objective = setup.objective;
  if (!objective) return 'Debug battle';
  return objective.kind === 'demolish'
    ? objectiveLine('demolish', objective.keep, objective.bridges, objective.seconds)
    : objectiveLine('holdTheLine', objective.keep, [], objective.seconds);
}

/** What a mission card is made from besides its setup. */
export type CardSource = {
  menu: MenuMission;
  map: MapDef;
  /** An ability's name by its id (`abilities.json`). */
  abilityName: (id: string) => string;
  example: boolean;
  /** The map's picture, if it has loaded. */
  picture: MapPicture | undefined;
};

/** `640 × 400 m`. */
export function areaText(map: MapDef): string {
  return `${count(map.width * map.cellSize)} × ${count(map.height * map.cellSize)} m`;
}

/** A mission's card, from its setup file, the menu's copy and the map (no sim needed). */
export function missionCard(id: MissionId, n: number, setup: MissionSetup, source: CardSource): MissionCard {
  const { map, menu } = source;
  const defender = new Set(setup.territory.defender);
  const index = new Map(map.sectors.map((s, i) => [s.name, i]));
  const keep = (setup.objective?.keep ?? []).flatMap((name) => index.get(name) ?? []);
  const territory: Holder[] = map.sectors.map((s) => (defender.has(s.name) ? 'defender' : 'attacker'));
  return {
    id,
    n,
    name: setup.briefing?.name ?? id,
    map: map.name,
    objective: setupObjectiveText(setup),
    question: menu.question,
    brief: setup.briefing?.text ?? '',
    length: menu.length,
    enemy: menu.enemy,
    budget: setup.start.kind === 'prep' ? setup.start.budget : 0,
    abilities: (setup.abilities?.[setup.player]?.use ?? []).map(source.abilityName),
    area: areaText(map),
    picture: source.picture,
    territory,
    keep,
    example: source.example,
  };
}

/** The briefing: the mission's name and text, the objective, the enemy, the budget and the
 * player's abilities. */
export function briefingView(catalog: Catalog, map: MapDef): BriefingView {
  const { mission } = catalog;
  const waves = `${mission.waves} ${mission.waves === 1 ? 'wave' : 'waves'}`;
  return {
    name: mission.briefing?.name ?? map.name,
    text: mission.briefing?.text ?? '',
    objective: mission.objective ? objectiveText(mission.objective, map) : '',
    enemy: mission.doctrine ? `${mission.doctrine} · ${waves}` : waves,
    budget: mission.budget,
    abilities: mission.abilities[mission.player].use.map((i) => catalog.abilities[i]?.name ?? `ability ${i}`),
  };
}
