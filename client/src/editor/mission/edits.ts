// Pure edits of a mission: each takes a `MissionSetup` and returns a new one. The mission
// tools (clicks on the map) and the mission form build on these.
import type { MissionSetup, ObjectiveDef, Prep, SuppliesDef, Vec2, WaveDef, WaveGroupDef } from '../../bridge/protocol';

export type Side = 'defender' | 'attacker';

const without = (list: readonly string[], name: string) => list.filter((n) => n !== name);
const toggled = (list: readonly string[], name: string) => (list.includes(name) ? without(list, name) : [...list, name]);

/** The prep, if the mission starts in one. */
export function prepOf(m: MissionSetup): Prep | undefined {
  return m.start.kind === 'prep' ? m.start : undefined;
}

function withPrep(m: MissionSetup, change: (p: Prep) => Prep): MissionSetup {
  if (m.start.kind !== 'prep') return m;
  return { ...m, start: { ...change(m.start), kind: 'prep' } };
}

/** Who holds a sector at the start. */
export function holder(m: MissionSetup, sector: string): Side | undefined {
  if (m.territory.defender.includes(sector)) return 'defender';
  if (m.territory.attacker.includes(sector)) return 'attacker';
  return undefined;
}

/** A sector passes to the other side (or to the defender, if nobody held it). A sector the
 * defender loses leaves its deployment area and the objective's keep. */
export function cycleTerritory(m: MissionSetup, sector: string): MissionSetup {
  const to: Side = holder(m, sector) === 'defender' ? 'attacker' : 'defender';
  const territory = {
    defender: to === 'defender' ? [...without(m.territory.defender, sector), sector] : without(m.territory.defender, sector),
    attacker: to === 'attacker' ? [...without(m.territory.attacker, sector), sector] : without(m.territory.attacker, sector),
  };
  let next: MissionSetup = { ...m, territory };
  if (to === 'attacker') {
    next = withPrep(next, (p) => ({ ...p, deploy: without(p.deploy, sector) }));
    if (next.objective) next = { ...next, objective: { ...next.objective, keep: without(next.objective.keep, sector) } };
  }
  return next;
}

export function toggleDeploy(m: MissionSetup, sector: string): MissionSetup {
  return withPrep(m, (p) => ({ ...p, deploy: toggled(p.deploy, sector) }));
}

export function toggleKeep(m: MissionSetup, sector: string): MissionSetup {
  if (!m.objective) return m;
  return { ...m, objective: { ...m.objective, keep: toggled(m.objective.keep, sector) } };
}

export function toggleDemolish(m: MissionSetup, bridge: string): MissionSetup {
  if (m.objective?.kind !== 'demolish') return m;
  return { ...m, objective: { ...m.objective, bridges: toggled(m.objective.bridges, bridge) } };
}

/** Half meters: as fine as anyone clicks. */
const snapped = (at: Vec2): Vec2 => ({ x: Math.round(at.x * 2) / 2, y: Math.round(at.y * 2) / 2 });

export function setHome(m: MissionSetup, side: Side, at: Vec2): MissionSetup {
  return { ...m, home: { ...m.home, [side]: snapped(at) } };
}

/** Where the player's command post stands (its middle). */
export function setCommandPost(m: MissionSetup, at: Vec2): MissionSetup {
  return { ...m, commandPost: { at: snapped(at) } };
}

/** The rules a mission without `supplies` plays by (the sim's defaults). */
export const DEFAULT_SUPPLIES = { bounty: 0, maxSquads: { defender: 60, attacker: 120 } } as const;

/** What kills pay, and how many squads may stand. */
export function setSupplies(m: MissionSetup, fields: Partial<SuppliesDef>): MissionSetup {
  return { ...m, supplies: { ...DEFAULT_SUPPLIES, ...m.supplies, ...fields } };
}

/** The objective as another kind, keeping what the kinds share. */
export function setObjectiveKind(m: MissionSetup, kind: ObjectiveDef['kind'] | 'none'): MissionSetup {
  if (kind === 'none') {
    const rest = { ...m };
    delete rest.objective;
    delete rest.score;
    return rest;
  }
  const keep = m.objective?.keep ?? [];
  const seconds = m.objective?.seconds ?? 600;
  const objective: ObjectiveDef = kind === 'holdTheLine' ? { kind, keep, seconds } : { kind, keep, seconds, bridges: m.objective?.kind === 'demolish' ? m.objective.bridges : [] };
  const score = m.score ?? { per: { held: 400, retaken: 200, kept: 10, supplies: 1, secondsLeft: 5 }, tiers: { silver: 1000, gold: 1500, platinum: 2000, diamond: 2500 } };
  return { ...m, objective, score };
}

const waves = (m: MissionSetup): WaveDef[] => m.attack?.waves ?? [];
const attackOf = (m: MissionSetup) => m.attack ?? { interval: 60, waves: [] };

function withWaves(m: MissionSetup, change: (w: WaveDef[]) => WaveDef[]): MissionSetup {
  return { ...m, attack: { ...attackOf(m), waves: change(waves(m)) } };
}

/** A new wave like the last one (or one group from the first entry). */
export function addWave(m: MissionSetup, entry: string, unit: string): MissionSetup {
  const last = waves(m).at(-1);
  return withWaves(m, (w) => [...w, last ? { groups: last.groups.map((g) => ({ ...g })) } : { groups: [{ unit, count: 1, from: entry }] }]);
}

export function removeWave(m: MissionSetup, wave: number): MissionSetup {
  return withWaves(m, (w) => w.filter((_, i) => i !== wave));
}

export function addGroup(m: MissionSetup, wave: number, group: WaveGroupDef): MissionSetup {
  return withWaves(m, (w) => w.map((x, i) => (i === wave ? { groups: [...x.groups, group] } : x)));
}

export function setGroup(m: MissionSetup, wave: number, index: number, group: WaveGroupDef): MissionSetup {
  return withWaves(m, (w) => w.map((x, i) => (i === wave ? { groups: x.groups.map((g, j) => (j === index ? group : g)) } : x)));
}

export function removeGroup(m: MissionSetup, wave: number, index: number): MissionSetup {
  return withWaves(m, (w) => w.map((x, i) => (i === wave ? { groups: x.groups.filter((_, j) => j !== index) } : x)));
}

/** The doctrine (`none`: scripted waves) or the interval between waves. */
export function setAttack(m: MissionSetup, fields: { doctrine: string | 'none' } | { interval: number }): MissionSetup {
  const { doctrine, ...rest } = attackOf(m);
  if ('interval' in fields) return { ...m, attack: { ...rest, ...(doctrine === undefined ? {} : { doctrine }), interval: fields.interval } };
  return { ...m, attack: { ...rest, ...(fields.doctrine === 'none' ? {} : { doctrine: fields.doctrine }) } };
}

/** A unit or structure taken off sale loses its limit too. */
export function setPrep(m: MissionSetup, fields: Partial<Pick<Prep, 'budget' | 'units' | 'structures'>>): MissionSetup {
  return withPrep(m, (p) => {
    const next = { ...p, ...fields };
    const { limits, ...rest } = next;
    if (!limits) return next;
    const kept = Object.fromEntries(Object.entries(limits).filter(([id]) => next.structures.includes(id) || next.units.includes(id)));
    return Object.keys(kept).length === 0 ? rest : { ...rest, limits: kept };
  });
}

/** Seconds after the assault starts that each wave arrives, at momentum 0. */
export function arrivals(m: MissionSetup): number[] {
  const interval = m.attack?.interval ?? 60;
  return waves(m).map((_, i) => i * interval);
}
