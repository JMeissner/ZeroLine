// The debrief in words (plans M10, Decision 9; M11.1, Decision 15): the sim supplies the
// facts (the result, with its breach and record), the client its tally, and this writes the
// lines. Hand-written, short.
import { decodeSectors, type Grid } from '../bridge/mapGrid';
import type { AbilityLook, Catalog, MapDef, MissionResult, ScoreCard, Tier, Vec2 } from '../bridge/protocol';

/** A side, as the record names it. */
type Side = 'defender' | 'attacker';
import type { BreakView, DebriefView } from '../state/store';
import { countdownText } from '../ui/format';
import { listText } from './briefingText';
import { enemyStory } from './debriefEnemy';
import { timeline } from './debriefTimeline';
import { sectorAt } from './strikeText';

const TICKS_PER_SECOND = 20;

const TIERS: Record<Tier, string> = {
  bronze: 'Bronze',
  silver: 'Silver',
  gold: 'Gold',
  platinum: 'Platinum',
  diamond: 'Diamond',
};

const TERMS: Record<ScoreCard['terms'][number]['kind'], (n: number) => string> = {
  held: (n) => `${n} ${n === 1 ? 'sector' : 'sectors'} held`,
  retaken: (n) => `${n} retaken`,
  kept: (n) => `${n} ${n === 1 ? 'soldier' : 'soldiers'} brought through`,
  supplies: (n) => `${n.toLocaleString('en-US')} Supplies left`,
  secondsLeft: (n) => `${countdownText(n)} to spare`,
};

/** What each strike's look is called. */
const NOUN: Record<AbilityLook, string> = {
  shells: 'artillery',
  bombs: 'air strikes',
  drone: 'drones',
  rockets: 'rocket strikes',
  missile: 'cruise missiles',
  awacs: 'AWACS flights',
  sweep: 'radar sweeps',
  loiter: 'loitering munitions',
  fighters: 'fighter patrols',
  gunship: 'gunship sorties',
  airlift: 'airlifts',
  paratroopers: 'paratroop drops',
};

const WORDS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'];

/** `Three`, `12`. */
function count(n: number): string {
  return WORDS[n] ?? String(n);
}

/** `once`, `twice`, `3 times`. */
function times(n: number): string {
  return n === 1 ? 'once' : n === 2 ? 'twice' : `${n} times`;
}

function sectorName(map: MapDef, sector: number): string {
  return map.sectors[sector]?.name ?? `sector ${sector}`;
}

/** `Tier name` of a card. */
export function tierText(tier: Tier): string {
  return TIERS[tier];
}

/** What the client counted that the record doesn't: for the stats and the chart. */
export type DebriefFacts = {
  /** The attacker's momentum once per game second of the assault. */
  momentum: number[];
  /** The player's squads seen in the battle, and the ones that broke or were destroyed. */
  bought: number;
  lost: number;
  /** Enemy soldiers seen killed. */
  enemyDead: number;
};

export const NO_FACTS: DebriefFacts = { momentum: [], bought: 0, lost: 0, enemyDead: 0 };

/** The headline: `Old town fell at 11:20`, `Held until 10:00`. */
export function debriefTitle(result: MissionResult, map: MapDef): string {
  const held = countdownText(result.held);
  const { outcome } = result;
  if (outcome.kind === 'won') {
    switch (outcome.reason) {
      case 'held':
        return `Held until ${held}`;
      case 'attackSpent':
        return `The attack broke at ${held}`;
      case 'bridgesDown':
        return `The bridges were down at ${held}`;
    }
  }
  const reason = outcome.reason;
  switch (reason.kind) {
    case 'sectorLost':
      return `${sectorName(map, reason.sector)} fell at ${held}`;
    case 'forceGone':
      return `Your last squads broke at ${held}`;
    case 'bridgesStanding':
      return `The bridges still stood at ${held}`;
    case 'commandPost':
      return `The command post was destroyed at ${held}`;
  }
}

/** Under the time-held meter: `3:40 short`, `held to the end`, `4:10 to spare`. */
function heldNote(result: MissionResult, seconds: number): string {
  const left = countdownText(Math.max(0, seconds - result.held));
  if (result.outcome.kind === 'lost') return result.outcome.reason.kind === 'bridgesStanding' ? 'time ran out' : `${left} short`;
  return result.outcome.reason === 'held' ? 'held to the end' : `${left} to spare`;
}

/** The debrief: the outcome and its reason, how it went, what broke, a win's score card,
 * the stats, the momentum and the timeline. */
export function debriefView(result: MissionResult, map: MapDef, catalog?: Catalog, facts: DebriefFacts = NO_FACTS): DebriefView {
  const at = (tick: number) => countdownText((tick - result.since) / TICKS_PER_SECOND);
  const player: Side = catalog?.mission.player ?? 'defender';
  const seconds = catalog?.mission.objective?.seconds ?? result.held;
  const name = catalog?.mission.briefing?.name;
  const broke = breaks(result, map, catalog);
  return {
    outcome: result.outcome.kind,
    mission: name ? `${map.name} · ${name}` : map.name,
    title: debriefTitle(result, map),
    story: story(result, map, at),
    enemy: enemyStory(result, map),
    held: result.held,
    seconds,
    heldNote: heldNote(result, seconds),
    card: result.card?.terms.map((t) => ({ label: TERMS[t.kind](t.count), points: t.points })),
    total: result.card?.total,
    tier: result.card?.tier,
    breaks: broke,
    momentum: facts.momentum,
    breakSeconds: breakTicks(result, player).map((tick) => (tick - result.since) / TICKS_PER_SECOND),
    timeline: timeline(result, map, player),
    stats: [
      { label: 'Squads lost', value: `${facts.lost} / ${facts.bought}` },
      { label: 'Enemy dead', value: facts.enemyDead.toLocaleString('en-US') },
      { label: 'Call-ins', value: String(result.counts.strikes[player]) },
      { label: 'Sectors lost', value: String(result.counts.lost) },
    ],
  };
}

/** The ticks the attacker took a sector from `player`, in order. */
function breakTicks(result: MissionResult, player: Side): number[] {
  return result.moments.filter((t) => t.moment.kind === 'sectorTaken' && t.moment.by !== player).map((t) => t.tick);
}

/** What broke: each sector the attacker took, in order and numbered as on the map, with its
 * time and why, from the record's moments in that sector before it fell (since it was
 * last taken): the player's squads that broke or were destroyed there, the enemy's strikes
 * on it, and the report that named it. */
export function breaks(result: MissionResult, map: MapDef, catalog?: Catalog): BreakView[] {
  const player: Side = catalog?.mission.player ?? 'defender';
  const grid: Grid<number> | undefined = map.sectorGrid ? decodeSectors(map) : undefined;
  const sectorOf = (at: Vec2) => (grid ? sectorAt(grid, map.cellSize, at) : undefined);
  const at = (tick: number) => countdownText((tick - result.since) / TICKS_PER_SECOND);
  /** Per sector, the tick it last changed hands. */
  const since = new Map<number, number>();
  const out: BreakView[] = [];
  for (const { tick, moment } of result.moments) {
    if (moment.kind !== 'sectorTaken') continue;
    const from = since.get(moment.sector) ?? -Infinity;
    since.set(moment.sector, tick);
    if (moment.by === player) continue;
    const before = result.moments.filter((m) => m.tick > from && m.tick <= tick);
    let brokeHere = 0;
    let destroyedHere = 0;
    const strikes: AbilityLook[] = [];
    let reported: number | undefined;
    for (const { tick: t, moment: m } of before) {
      if ((m.kind === 'squadBroke' || m.kind === 'squadDestroyed') && m.side === player && sectorOf(m.at) === moment.sector) {
        if (m.kind === 'squadBroke') brokeHere += 1;
        else destroyedHere += 1;
      } else if (m.kind === 'strike' && m.side !== player && sectorOf(m.at) === moment.sector) {
        strikes.push(catalog?.abilities[m.ability]?.look ?? 'shells');
      } else if (m.kind === 'massing' && m.sector === moment.sector && reported === undefined) {
        reported = t;
      }
    }
    const why: string[] = [];
    const losses: string[] = [];
    if (brokeHere > 0) losses.push(`${brokeHere} ${brokeHere === 1 ? 'squad' : 'squads'} broke`);
    if (destroyedHere > 0) losses.push(`${destroyedHere} destroyed`);
    if (losses.length > 0) why.push(losses.join(', '));
    if (strikes.length > 0) {
      const same = strikes.every((s) => s === strikes[0]);
      const noun = same && strikes[0] ? NOUN[strikes[0]] : 'strikes';
      why.push(`Enemy ${noun} hit it ${times(strikes.length)}`);
    }
    why.push(reported === undefined ? 'Taken without a report' : `Massing reported at ${at(reported)}`);
    out.push({ n: out.length + 1, sector: sectorName(map, moment.sector), at: at(tick), why });
  }
  return out;
}

/** How it went: `It started at Old town. The enemy massed there from 2:10 and took it at
 * 3:05. Three of your squads broke there; enemy strikes hit it twice.`, then every sector
 * lost after it, in order. */
export function story(result: MissionResult, map: MapDef, at: (tick: number) => string): string[] {
  const breach = result.breach;
  if (!breach) return ['No sector fell.'];
  const name = sectorName(map, breach.sector);
  const lines = [`It started at ${name}.`];
  lines.push(
    breach.reported === undefined
      ? `The enemy took it at ${at(breach.taken)} without a report.`
      : `The enemy massed there from ${at(breach.reported)} and took it at ${at(breach.taken)}.`,
  );
  const losses: string[] = [];
  if (breach.broke > 0) losses.push(`${count(breach.broke)} of your squads broke there`);
  if (breach.destroyed > 0) {
    const what = breach.destroyed === 1 ? 'squad was' : 'squads were';
    losses.push(`${count(breach.destroyed).toLowerCase()} ${what} destroyed`);
  }
  if (breach.strikes > 0) losses.push(`enemy strikes hit it ${times(breach.strikes)}`);
  if (losses.length > 0) {
    const [first = '', ...rest] = losses;
    const sentence = [first.charAt(0).toUpperCase() + first.slice(1), ...rest].join('; ');
    lines.push(`${sentence}.`);
  }
  const later = result.moments
    .filter((t) => t.moment.kind === 'sectorTaken' && t.moment.by === 'attacker' && t.tick > breach.taken)
    .map((t) => (t.moment.kind === 'sectorTaken' ? `${sectorName(map, t.moment.sector)} at ${at(t.tick)}` : ''));
  if (later.length > 0) lines.push(`Then ${listText(later)}.`);
  return lines;
}
