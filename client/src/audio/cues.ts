// What each presentation event, command and UI action sounds like, as cue keys for the bank.
// Keys run from the most specific to the least (`killed:apc:enemy`, `killed:apc`,
// `killed:enemy`, `killed`), and the bank plays the first it knows: so the JSON can give
// every unit its own death sound, or one for all, or a deliberate silence (`null`).
import type { Command, PresentationEvent, Vec2 } from '../bridge/protocol';
import type { ExplosionDef } from './bank';
import { clamp } from './space';

/** A side as the events name it. */
export type Side = Extract<PresentationEvent, { kind: 'shot' }>['side'];

/** What the cues need to know of the battle: content ids by catalog index, the map's
 * destructibles, and whose side the player is on. */
export type CueContext = {
  player: Side;
  ticksPerSecond: number;
  weapons: readonly string[];
  units: readonly string[];
  /** Aircraft ids by catalog index (none in older callers: every crash plays the default). */
  aircraft?: readonly string[];
  /** Per ability: its id and the seconds from the cast to its first impact. */
  abilities: readonly { id: string; warning: number }[];
  destructibles: readonly { kind: 'bridge' | 'building'; at: Vec2 }[];
};

export type Cue = {
  keys: string[];
  /** Where in the world (m); none for a sound heard flat (radio, UI). */
  at: Vec2 | undefined;
  /** Playback rate on top of the sound's own (a bigger blast plays lower). */
  rate: number;
  /** The sim tick of a strike's first impact: a sound with a `lead` starts that long before. */
  impactTick: number | undefined;
};

/** Cue keys for `kind`, most specific first: kind:id:rel, kind:id, kind:rel, kind. */
export function ladder(kind: string, id?: string, rel?: string): string[] {
  const keys = [];
  if (id !== undefined && rel !== undefined) keys.push(`${kind}:${id}:${rel}`);
  if (id !== undefined) keys.push(`${kind}:${id}`);
  if (rel !== undefined) keys.push(`${kind}:${rel}`);
  keys.push(kind);
  return keys;
}

function cue(keys: string[], at?: Vec2, rate = 1, impactTick?: number): Cue {
  return { keys, at, rate, impactTick };
}

/** The player's own side, or the enemy's. */
function rel(side: Side, ctx: CueContext): 'own' | 'enemy' {
  return side === ctx.player ? 'own' : 'enemy';
}

/** A blast of `radius` m: bigger plays lower (and so longer). */
export function blastRate(radius: number, def: ExplosionDef): number {
  return clamp(Math.pow(def.radius / Math.max(radius, 0.1), def.exponent), def.minRate, def.maxRate);
}

/**
 * The cue of one event at sim tick `tick`, or none. Shots aren't cued one by one (the
 * firefight groups them); the events that aren't for the player's ears have no cue keys of
 * their own but still get looked up, so the JSON documents their silence.
 */
export function eventCue(event: PresentationEvent, tick: number, ctx: CueContext, blasts: ExplosionDef): Cue | undefined {
  switch (event.kind) {
    case 'shot':
      return undefined;
    case 'airShot':
      return cue([`airShot:${ctx.weapons[event.weapon] ?? ''}`, 'airShot'], event.from);
    case 'aircraftDowned':
      return cue(['aircraftDowned'], event.at);
    case 'aircraftSpotted': // the radio's warning
      return cue(['aircraftSpotted']);
    case 'aircraftCrashed':
      return cue([`aircraftCrashed:${ctx.aircraft?.[event.aircraft] ?? ''}`, 'aircraftCrashed'], event.at);
    case 'channel': // silent: the explosion it comes from is heard
      return cue(['channel'], event.from);
    case 'explosion': {
      const from = event.from;
      const id = from.kind === 'ability' ? ctx.abilities[from.ability]?.id : from.kind;
      const keys = from.kind === 'ability' ? [`explosion:${id}`, 'explosion:ability', 'explosion'] : [`explosion:${from.kind}`, 'explosion'];
      return cue(keys, event.at, blastRate(event.radius, blasts));
    }
    case 'killed':
      return cue(ladder('killed', ctx.units[event.unit], rel(event.side, ctx)), event.at);
    case 'squadBroke':
      return cue(ladder('squadBroke', ctx.units[event.unit], rel(event.side, ctx)), event.at);
    case 'squadDestroyed':
      return cue(ladder('squadDestroyed', ctx.units[event.unit], rel(event.side, ctx)), event.at);
    case 'squadRallied':
      return cue(ladder('squadRallied', undefined, rel(event.side, ctx)));
    case 'squadLanded': // out of the air and on its feet
    case 'liftMissed': // its helicopter turns back empty
      return cue([event.kind], event.at);
    case 'squadRecruited': // reports in from the command post
      return cue(ladder('squadRecruited', ctx.units[event.unit], rel(event.side, ctx)), event.at);
    case 'jumped':
      return cue(['jumped'], event.at);
    case 'garrisoned':
      return cue(ladder('garrisoned', undefined, rel(event.side, ctx)), ctx.destructibles[event.building]?.at);
    case 'wired':
      return cue(ladder('wired', undefined, rel(event.side, ctx)), ctx.destructibles[event.bridge]?.at);
    case 'demolished': {
      const target = ctx.destructibles[event.target];
      return cue(ladder('demolished', target?.kind), target?.at);
    }
    case 'strikeCalled': {
      const ability = ctx.abilities[event.ability];
      const impact = ability ? tick + Math.round(ability.warning * ctx.ticksPerSecond) : undefined;
      return cue(ladder('strikeCalled', ability?.id, rel(event.side, ctx)), event.at, 1, impact);
    }
    case 'intel': {
      const report = event.report;
      const keys = report.kind === 'massing' && report.armor ? [`intel:massing:armor`, 'intel:massing', 'intel'] : [`intel:${report.kind}`, 'intel'];
      return cue(keys);
    }
    case 'sectorTaken':
      return cue(ladder('sectorTaken', undefined, rel(event.by, ctx)));
    case 'missionResolved':
      return cue([`missionResolved:${event.result.outcome.kind}`, 'missionResolved']);
    case 'waveArrived':
    case 'assaultStarted':
    case 'commandRejected':
    case 'squadWithdrawn':
    case 'commanderRejected':
    case 'defense':
      return cue([event.kind]);
  }
}

/** The player sent an order (`command:deploy`, `command:useAbility`). */
export function commandCue(command: Command): Cue {
  return cue([`command:${command.order.kind}`, 'command']);
}

/** Something of the interface's own (`ui:click`, `ui:speed`). */
export function uiCue(name: string): Cue {
  return cue([`ui:${name}`]);
}
