// The objective in words, from the catalog and the map's names: for the mission list, the
// briefing and the objective panel. Hand-written, short.
import type { Catalog, CatalogObjective, MapDef, MissionSetup } from '../bridge/protocol';
import type { BriefingView, MissionCard, MissionId } from '../state/store';
import { countdownText } from '../ui/AssaultBar';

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

/** A mission in the list, from its setup file (no sim needed). */
export function missionCard(id: MissionId, setup: MissionSetup): MissionCard {
  const objective = setup.objective;
  const line = !objective
    ? 'Debug battle'
    : objective.kind === 'demolish'
      ? objectiveLine('demolish', objective.keep, objective.bridges, objective.seconds)
      : objectiveLine('holdTheLine', objective.keep, [], objective.seconds);
  return { id, name: setup.briefing?.name ?? id, objective: line };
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
