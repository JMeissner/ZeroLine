// The debrief in words (plan M10, Decision 9): the sim supplies the facts (the result, with
// its breach and record), this writes the lines. Hand-written, short.
import type { MapDef, MissionResult, ScoreCard, Tier } from '../bridge/protocol';
import type { DebriefView } from '../state/store';
import { countdownText } from '../ui/AssaultBar';
import { listText } from './briefingText';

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
  budget: (n) => `${n.toLocaleString('en-US')} budget left`,
  secondsLeft: (n) => `${countdownText(n)} to spare`,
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

/** The debrief: the outcome and its reason, how it went, and a win's score card. */
export function debriefView(result: MissionResult, map: MapDef): DebriefView {
  const at = (tick: number) => countdownText((tick - result.since) / TICKS_PER_SECOND);
  const held = countdownText(result.held);
  const tier = result.card ? ` · ${TIERS[result.card.tier]}` : '';
  const { outcome } = result;
  let title: string;
  if (outcome.kind === 'won') {
    switch (outcome.reason) {
      case 'held':
        title = `Won: held until ${held}${tier}`;
        break;
      case 'attackSpent':
        title = `Won: the attack broke at ${held}${tier}`;
        break;
      case 'bridgesDown':
        title = `Won: the bridges were down at ${held}${tier}`;
        break;
    }
  } else {
    const reason = outcome.reason;
    switch (reason.kind) {
      case 'sectorLost':
        title = `Lost: ${sectorName(map, reason.sector)} fell at ${held}`;
        break;
      case 'forceGone':
        title = `Lost: your last squads broke at ${held}`;
        break;
      case 'bridgesStanding':
        title = `Lost: the bridges still stood at ${held}`;
        break;
    }
  }
  return {
    outcome: outcome.kind,
    title,
    story: story(result, map, at),
    card: result.card?.terms.map((t) => ({ label: TERMS[t.kind](t.count), points: t.points })),
    total: result.card?.total,
  };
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
