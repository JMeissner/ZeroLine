// A sector, entry or bridge of the map renamed: every reference a mission makes to it,
// rewritten (territory, deployment area, keep, demolish targets, waves' entries, and the
// example defense's buildings and bridges).
import type { Defense, MissionSetup } from '../../bridge/protocol';

/** What was renamed: a sector, an entry, or a destructible (bridge or building). */
export type Renamed = { kind: 'sector' | 'entry' | 'destructible'; from: string; to: string };

const swap = (list: readonly string[], r: Renamed) => list.map((n) => (n === r.from ? r.to : n));

/** What a feature's new name renames, for the missions: a sector, an entry, a bridge or a
 * building. */
export function renamedBy(list: string, before: { name?: string; kind?: string } | undefined, after: { name?: string; kind?: string }): Renamed | undefined {
  const from = before?.name;
  const to = after.name;
  if (from === undefined || to === undefined || from === to || from === '') return undefined;
  if (list === 'sectors') return { kind: 'sector', from, to };
  if (list === 'points' && before?.kind === 'entry' && after.kind === 'entry') return { kind: 'entry', from, to };
  if (list === 'bridges' || list === 'buildings') return { kind: 'destructible', from, to };
  return undefined;
}

export function renameInMission(m: MissionSetup, r: Renamed): MissionSetup {
  if (r.from === r.to) return m;
  switch (r.kind) {
    case 'sector': {
      let next: MissionSetup = { ...m, territory: { defender: swap(m.territory.defender, r), attacker: swap(m.territory.attacker, r) } };
      if (next.start.kind === 'prep') next = { ...next, start: { ...next.start, deploy: swap(next.start.deploy, r) } };
      if (next.objective) next = { ...next, objective: { ...next.objective, keep: swap(next.objective.keep, r) } };
      return next;
    }
    case 'entry': {
      if (!m.attack) return m;
      return { ...m, attack: { ...m.attack, waves: (m.attack.waves ?? []).map((w) => ({ groups: w.groups.map((g) => (g.from === r.from ? { ...g, from: r.to } : g)) })) } };
    }
    case 'destructible': {
      let next = m;
      if (next.objective?.kind === 'demolish') next = { ...next, objective: { ...next.objective, bridges: swap(next.objective.bridges, r) } };
      if (next.start.kind === 'prep' && next.start.defense) next = { ...next, start: { ...next.start, defense: renameInDefense(next.start.defense, r) } };
      return next;
    }
  }
}

export function renameInDefense(d: Defense, r: Renamed): Defense {
  if (r.kind !== 'destructible' || !d.squads) return d;
  return {
    ...d,
    squads: d.squads.map((s) => {
      const to = s.to;
      if (to.kind === 'building' && to.building === r.from) return { ...s, to: { ...to, building: r.to } };
      if (to.kind === 'wire' && to.bridge === r.from) return { ...s, to: { ...to, bridge: r.to } };
      return s;
    }),
  };
}
