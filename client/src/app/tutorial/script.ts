// The tutorial's script (`content/tutorial.json`, plan M12, Decisions 2 and 3): the mission
// it plays, its seed, the mission it leads to, and the steps in order. Each step is a card,
// what the player does to move on, and what the battle does then. Parsed with every name
// checked against the content, the map, the missions and the anchors the UI declares, so a
// renamed unit or element fails the tests instead of a card pointing at nothing. Sectors,
// units and the rest are resolved to indices here.
import type { MapDef, MissionSetup, Vec2 } from '../../bridge/protocol';
import { SQUAD_STATUSES, type SquadStatus } from '../../bridge/snapshot';
import type { MissionId } from '../../state/store';
import { TUTORIAL_ANCHORS, type TutorialAnchor } from '../../state/tutorial';

/** Where an order lands: a sector, or the sector the player lost last. */
export type Place = { kind: 'sector'; sector: number } | { kind: 'lost' };

/** What a card points at (and where the camera goes). */
export type Target =
  | { kind: 'ui'; anchor: TutorialAnchor }
  | { kind: 'sectors'; sectors: number[] }
  /** A bridge or building, by its index in the map. */
  | { kind: 'destructible'; destructible: number }
  | { kind: 'point'; at: Vec2 }
  /** The player's first squad of the unit, or in the status. */
  | { kind: 'squad'; unit: number | undefined; status: SquadStatus | undefined }
  /** Where the enemy last reported a gathering. */
  | { kind: 'massing' }
  /** The sector the player lost last. */
  | { kind: 'lost' };

/** The order a `do` step waits for. Units, structures, abilities and bridges by index. */
export type OrderMatch =
  | { kind: 'deploy'; unit: number; in: Place | undefined; building: number | undefined }
  | { kind: 'build'; structure: number; in: Place | undefined }
  | { kind: 'wire'; bridge: number }
  | { kind: 'blow'; bridge: number }
  | { kind: 'startAssault' }
  | { kind: 'useAbility'; ability: number; in: Place | undefined }
  | { kind: 'advance' | 'assault'; in: Place | undefined };

/** Something about the battle a step waits for or depends on. */
export type Fact =
  /** The enemy's last report is of this kind (on this sector). */
  | { kind: 'report'; report: 'massing' | 'attacking'; sector: number | undefined }
  /** A sector changed hands since the wait began. */
  | { kind: 'sectorTaken'; by: 'attacker' | 'defender'; sector: Place | undefined }
  /** One of the player's squads is in this status. */
  | { kind: 'squadStatus'; status: SquadStatus }
  | { kind: 'wired'; bridge: number }
  /** The step's own cast has landed. */
  | { kind: 'impacts' }
  /** The squad the step ordered has got there. */
  | { kind: 'arrived' }
  /** The player holds less ground than at the start. */
  | { kind: 'sectorLost' }
  | { kind: 'ownSquads'; unit: number | undefined }
  | { kind: 'resolved' }
  | { kind: 'not'; fact: Fact }
  | { kind: 'all'; facts: Fact[] };

export type Act =
  | { kind: 'read' }
  /** `others`: whether other commands are dropped (and the card locks the screen) or pass. */
  | { kind: 'do'; order: OrderMatch; hint: string; others: 'drop' | 'pass' }
  /** The last card: it points at what comes next. */
  | { kind: 'end' };

/** After the act: the battle runs until `until` or `max` game seconds (fast, or at the
 * player's pace), then `watch` game seconds at 1x before the next card. */
export type Then = { until: Fact | undefined; max: number; watch: number; pace: 'fast' | 'player' };

export type Stage = 'prep' | 'assault' | 'debrief';

export type Step = { id: string; stage: Stage; text: string; show: Target[]; when: Fact | undefined; act: Act; then: Then | undefined };

export type TutorialScript = { mission: MissionId; seed: bigint; next: MissionId; steps: Step[] };

/** What the names in a script are checked against. Content lists in file order: indices
 * into them are the catalog's. */
export type ScriptContext = {
  content: { units: readonly { id: string }[]; structures: readonly { id: string }[]; abilities: readonly { id: string; cost: number }[] };
  map: MapDef;
  missions: Readonly<Record<MissionId, MissionSetup>>;
};

/** The longest card text. */
const MAX_TEXT = 240;
const STAGES: readonly Stage[] = ['prep', 'assault', 'debrief'];
/** `in` names the sector the player lost last with these words. */
export const LOST = 'the lost sector';

type Json = Record<string, unknown>;

class Reader {
  constructor(
    private readonly ctx: ScriptContext,
    private readonly mission: MissionSetup,
  ) {}

  fail(where: string, problem: string): never {
    throw new Error(`tutorial.json: ${where}: ${problem}`);
  }

  record(value: unknown, where: string): Json {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) this.fail(where, 'must be an object');
    return value as Json;
  }

  text(value: unknown, where: string): string {
    if (typeof value !== 'string' || value.trim() === '') this.fail(where, 'must be text');
    return value;
  }

  seconds(value: unknown, where: string): number {
    if (typeof value !== 'number' || !Number.isFinite(value) || value < 0 || value > 1200) this.fail(where, 'must be 0–1200 seconds');
    return value;
  }

  index(list: readonly { id: string }[], value: unknown, what: string, where: string): number {
    const id = this.text(value, where);
    const i = list.findIndex((x) => x.id === id);
    if (i < 0) this.fail(where, `no ${what} "${id}"`);
    return i;
  }

  unit(value: unknown, where: string): number {
    return this.index(this.ctx.content.units, value, 'unit', where);
  }

  sector(value: unknown, where: string): number {
    const name = this.text(value, where);
    const i = this.ctx.map.sectors.findIndex((s) => s.name === name);
    if (i < 0) this.fail(where, `no sector "${name}" on ${this.ctx.map.name}`);
    return i;
  }

  destructible(value: unknown, kind: 'bridge' | 'building', where: string): number {
    const name = this.text(value, where);
    const i = this.ctx.map.destructibles.findIndex((d) => d.name === name && d.kind === kind);
    if (i < 0) this.fail(where, `no ${kind} "${name}" on ${this.ctx.map.name}`);
    return i;
  }

  place(value: unknown, where: string): Place | undefined {
    if (value === undefined) return undefined;
    return value === LOST ? { kind: 'lost' } : { kind: 'sector', sector: this.sector(value, where) };
  }

  anchor(value: unknown, where: string): TutorialAnchor {
    const anchor = this.text(value, where);
    const [family, id] = anchor.split('.', 2);
    const prep = this.mission.start.kind === 'prep' ? this.mission.start : undefined;
    if (family === 'palette' && id !== undefined) {
      if (prep?.units.includes(id) || prep?.structures.includes(id)) return anchor as TutorialAnchor;
      this.fail(where, `"${id}" isn't for sale in ${this.ctx.map.name}'s tutorial`);
    }
    if (family === 'ability' && id !== undefined) {
      if (this.mission.abilities?.defender?.use.includes(id)) return anchor as TutorialAnchor;
      this.fail(where, `"${id}" isn't one of the player's abilities`);
    }
    if ((TUTORIAL_ANCHORS as readonly string[]).includes(anchor)) return anchor as TutorialAnchor;
    return this.fail(where, `no UI anchor "${anchor}" (anchors: ${TUTORIAL_ANCHORS.join(', ')}, palette.<id>, ability.<id>)`);
  }

  target(value: unknown, where: string): Target {
    const t = this.record(value, where);
    switch (t.kind) {
      case 'ui':
        return { kind: 'ui', anchor: this.anchor(t.anchor, `${where}.anchor`) };
      case 'sectors': {
        if (!Array.isArray(t.sectors) || t.sectors.length === 0) this.fail(`${where}.sectors`, 'must be a list of sector names');
        return { kind: 'sectors', sectors: t.sectors.map((s: unknown, i) => this.sector(s, `${where}.sectors[${i}]`)) };
      }
      case 'bridge':
        return { kind: 'destructible', destructible: this.destructible(t.bridge, 'bridge', `${where}.bridge`) };
      case 'building':
        return { kind: 'destructible', destructible: this.destructible(t.building, 'building', `${where}.building`) };
      case 'point': {
        const at = this.record(t.at, `${where}.at`);
        if (typeof at.x !== 'number' || typeof at.y !== 'number') this.fail(`${where}.at`, 'must be { x, y } in meters');
        return { kind: 'point', at: { x: at.x, y: at.y } };
      }
      case 'squad':
        return {
          kind: 'squad',
          unit: t.unit === undefined ? undefined : this.unit(t.unit, `${where}.unit`),
          status: t.status === undefined ? undefined : this.status(t.status, `${where}.status`),
        };
      case 'massing':
      case 'lost':
        return { kind: t.kind };
      default:
        return this.fail(`${where}.kind`, 'must be ui, sectors, bridge, building, point, squad, massing or lost');
    }
  }

  status(value: unknown, where: string): SquadStatus {
    const status = this.text(value, where);
    if (!(SQUAD_STATUSES as readonly string[]).includes(status)) this.fail(where, `must be one of ${SQUAD_STATUSES.join(', ')}`);
    return status as SquadStatus;
  }

  order(value: unknown, stage: Stage, where: string): OrderMatch {
    const o = this.record(value, where);
    const prep = this.mission.start.kind === 'prep' ? this.mission.start : undefined;
    const sold = (list: readonly string[] | undefined, id: unknown, field: string) => {
      if (!list?.includes(id as string)) this.fail(`${where}.${field}`, `"${String(id)}" isn't for sale in the mission`);
    };
    switch (o.kind) {
      case 'deploy': {
        const unit = this.unit(o.unit, `${where}.unit`);
        sold(prep?.units, o.unit, 'unit');
        const building = o.building === undefined ? undefined : this.destructible(o.building, 'building', `${where}.building`);
        return { kind: 'deploy', unit, in: this.place(o.in, `${where}.in`), building };
      }
      case 'build': {
        const structure = this.index(this.ctx.content.structures, o.structure, 'structure', `${where}.structure`);
        sold(prep?.structures, o.structure, 'structure');
        return { kind: 'build', structure, in: this.place(o.in, `${where}.in`) };
      }
      case 'wire':
      case 'blow':
        return { kind: o.kind, bridge: this.destructible(o.bridge, 'bridge', `${where}.bridge`) };
      case 'startAssault':
        if (stage !== 'prep') this.fail(`${where}.kind`, 'the assault starts in prep');
        return { kind: 'startAssault' };
      case 'useAbility': {
        const ability = this.index(this.ctx.content.abilities, o.ability, 'ability', `${where}.ability`);
        if (!this.mission.abilities?.defender?.use.includes(o.ability as string)) this.fail(`${where}.ability`, `the player hasn't "${String(o.ability)}"`);
        return { kind: 'useAbility', ability, in: this.place(o.in, `${where}.in`) };
      }
      case 'advance':
      case 'assault':
        return { kind: o.kind, in: this.place(o.in, `${where}.in`) };
      default:
        return this.fail(`${where}.kind`, 'must be deploy, build, wire, blow, startAssault, useAbility, advance or assault');
    }
  }

  fact(value: unknown, where: string): Fact {
    const f = this.record(value, where);
    switch (f.kind) {
      case 'report':
        if (f.report !== 'massing' && f.report !== 'attacking') this.fail(`${where}.report`, 'must be massing or attacking');
        return { kind: 'report', report: f.report, sector: f.sector === undefined ? undefined : this.sector(f.sector, `${where}.sector`) };
      case 'sectorTaken':
        if (f.by !== 'attacker' && f.by !== 'defender') this.fail(`${where}.by`, 'must be attacker or defender');
        return { kind: 'sectorTaken', by: f.by, sector: this.place(f.sector, `${where}.sector`) };
      case 'squadStatus':
        return { kind: 'squadStatus', status: this.status(f.status, `${where}.status`) };
      case 'wired':
        return { kind: 'wired', bridge: this.destructible(f.bridge, 'bridge', `${where}.bridge`) };
      case 'ownSquads':
        return { kind: 'ownSquads', unit: f.unit === undefined ? undefined : this.unit(f.unit, `${where}.unit`) };
      case 'impacts':
      case 'arrived':
      case 'sectorLost':
      case 'resolved':
        return { kind: f.kind };
      case 'not':
        return { kind: 'not', fact: this.fact(f.fact, `${where}.fact`) };
      case 'all':
        if (!Array.isArray(f.facts) || f.facts.length === 0) this.fail(`${where}.facts`, 'must be a list of facts');
        return { kind: 'all', facts: f.facts.map((x: unknown, i) => this.fact(x, `${where}.facts[${i}]`)) };
      default:
        return this.fail(`${where}.kind`, 'must be report, sectorTaken, squadStatus, wired, impacts, arrived, sectorLost, ownSquads, resolved, not or all');
    }
  }

  act(value: unknown, stage: Stage, where: string): Act {
    if (value === 'read' || value === 'end') return { kind: value };
    const a = this.record(value, where);
    if (a.kind !== 'do') this.fail(`${where}`, 'must be "read", "end" or { kind: "do", order, hint }');
    if (a.others !== undefined && a.others !== 'drop' && a.others !== 'pass') this.fail(`${where}.others`, 'must be drop or pass');
    return { kind: 'do', order: this.order(a.order, stage, `${where}.order`), hint: this.text(a.hint, `${where}.hint`), others: a.others ?? 'drop' };
  }

  then(value: unknown, act: Act, where: string): Then | undefined {
    if (value === undefined) return undefined;
    const t = this.record(value, where);
    if (t.max === undefined) this.fail(`${where}.max`, 'every wait needs a max, so no step dead-ends');
    if (t.pace !== undefined && t.pace !== 'fast' && t.pace !== 'player') this.fail(`${where}.pace`, 'must be fast or player');
    const until = t.until === undefined ? undefined : this.fact(t.until, `${where}.until`);
    const order = act.kind === 'do' ? act.order.kind : undefined;
    const uses = (fact: Fact | undefined, kind: 'impacts' | 'arrived'): boolean =>
      fact !== undefined && (fact.kind === kind || (fact.kind === 'not' && uses(fact.fact, kind)) || (fact.kind === 'all' && fact.facts.some((x) => uses(x, kind))));
    if (uses(until, 'impacts') && order !== 'useAbility') this.fail(`${where}.until`, 'impacts needs a useAbility step');
    if (uses(until, 'arrived') && order !== 'advance' && order !== 'assault') this.fail(`${where}.until`, 'arrived needs an advance or assault step');
    return {
      until,
      max: this.seconds(t.max, `${where}.max`),
      watch: t.watch === undefined ? 0 : this.seconds(t.watch, `${where}.watch`),
      pace: t.pace ?? 'fast',
    };
  }
}

/** The script, or an error naming the first problem's step and field. */
export function parseTutorial(json: unknown, ctx: ScriptContext): TutorialScript {
  const fail = (where: string, problem: string): never => {
    throw new Error(`tutorial.json: ${where}: ${problem}`);
  };
  if (typeof json !== 'object' || json === null) return fail('the file', 'must be an object');
  const root = json as Json;
  const missionId = typeof root.mission === 'string' ? root.mission : fail('mission', 'must be text');
  const mission = ctx.missions[missionId] ?? fail('mission', `"${missionId}" is not a mission the client has`);
  const next = typeof root.next === 'string' ? root.next : fail('next', 'must be text');
  if (!ctx.missions[next]) fail('next', `"${next}" is not a mission the client has`);
  if (typeof root.seed !== 'number' || !Number.isSafeInteger(root.seed) || root.seed < 0) fail('seed', 'must be a whole number');
  if (mission.start.kind !== 'prep') fail('mission', 'must start in prep');
  const r = new Reader(ctx, mission);
  const stages = r.record(root.steps, 'steps');
  const steps: Step[] = [];
  const ids = new Set<string>();
  for (const stage of STAGES) {
    const list = stages[stage];
    if (!Array.isArray(list) || list.length === 0) return fail(`steps.${stage}`, 'must be a list of steps');
    list.forEach((value: unknown, i) => {
      const s = r.record(value, `steps.${stage}[${i}]`);
      const id = r.text(s.id, `steps.${stage}[${i}].id`);
      if (ids.has(id)) fail(`step "${id}"`, 'the id is used twice');
      ids.add(id);
      const where = `step "${id}"`;
      const text = r.text(s.text, `${where}.text`);
      if (text.length > MAX_TEXT) fail(`${where}.text`, `is ${text.length} characters, at most ${MAX_TEXT}`);
      if (s.show !== undefined && !Array.isArray(s.show)) fail(`${where}.show`, 'must be a list of targets');
      const show = ((s.show as unknown[] | undefined) ?? []).map((t, j) => r.target(t, `${where}.show[${j}]`));
      const act = r.act(s.act, stage, `${where}.act`);
      steps.push({
        id,
        stage,
        text,
        show,
        when: s.when === undefined ? undefined : r.fact(s.when, `${where}.when`),
        act,
        then: r.then(s.then, act, `${where}.then`),
      });
    });
  }
  steps.forEach((s, i) => {
    if (s.act.kind === 'end' && i !== steps.length - 1) fail(`step "${s.id}".act`, 'only the last step ends');
  });
  if (steps.at(-1)?.act.kind !== 'end') fail(`step "${steps.at(-1)?.id}".act`, 'the last step must be "end"');
  const start = mission.abilities?.defender?.commandPoints?.start ?? 0;
  const cost = steps.reduce((sum, s) => sum + (s.act.kind === 'do' && s.act.order.kind === 'useAbility' ? (ctx.content.abilities[s.act.order.ability]?.cost ?? 0) : 0), 0);
  if (cost > start) fail('mission', `starts with ${start} command points; the steps' casts cost ${cost}`);
  return { mission: missionId, seed: BigInt(root.seed as number), next, steps };
}
