// The debrief's "How the enemy fought" (plan M17): how the enemy commander attacked, when
// it changed and why, where its pushes failed and which gatherings it moved. Hand-written,
// short; none of it when the waves were scripted.
import type { MapDef, MissionResult, Tactic, Why } from '../bridge/protocol';
import { countdownText } from '../ui/format';
import { listText } from './briefingText';

const TICKS_PER_SECOND = 20;
/** At most this many moved gatherings are told. */
const SHIFTS = 3;

/** A tactic's name, for the timeline. */
export const TACTIC_NAME: Record<Tactic, string> = {
  mass: 'Massed pushes',
  probe: 'Recon in force',
  broad: 'Broad front',
  pinAndFlank: 'Hammer and anvil',
  bypass: 'Armored thrust',
  feint: 'Feint',
  siege: 'Siege',
  infiltrate: 'Infiltrators',
};

/** A tactic, in a sentence. */
const TACTIC: Record<Tactic, string> = {
  mass: 'massed pushes',
  probe: 'recon in force',
  broad: 'a broad front',
  pinAndFlank: 'hammer and anvil',
  bypass: 'an armored thrust',
  feint: 'a feint',
  siege: 'a siege',
  infiltrate: 'infiltrators',
};

/** Why it picked a tactic, as the end of `… because ___.` (none for its orders). */
const WHY: Record<Why, string | undefined> = {
  plan: undefined,
  habit: 'it favors it',
  armor: 'it had armor to lead',
  antiTank: 'it had seen your anti-tank weapons',
  mg: 'it had seen your machine guns',
  shelled: 'your fire was hitting it',
  setbacks: 'its pushes had failed',
  artillery: 'its guns were ready',
  wide: 'it had many ways in',
  change: 'it wanted to change its game',
};

function because(why: Why): string {
  const reason = WHY[why];
  return reason === undefined ? '' : ` because ${reason}`;
}

/** `once`, `twice`, `3 times`. */
function times(n: number): string {
  return n === 1 ? 'once' : n === 2 ? 'twice' : `${n} times`;
}

/** In time order: `It opened with recon in force.`, `At 2:33 it switched to a siege because
 * its guns were ready.`, `At 5:10 it moved a push from Old town to Mill quarter.`; then
 * `Its pushes failed at North crossing twice and Old town.` */
export function enemyStory(result: MissionResult, map: MapDef): string[] {
  const at = (tick: number) => countdownText(Math.max(0, (tick - result.since) / TICKS_PER_SECOND));
  const name = (sector: number) => map.sectors[sector]?.name ?? `sector ${sector}`;
  const lines: string[] = [];
  const failed = new Map<number, number>();
  let plays = 0;
  let shifts = 0;
  for (const { tick, moment } of result.moments) {
    switch (moment.kind) {
      case 'plays': {
        const tactic = TACTIC[moment.tactic];
        lines.push(
          plays === 0
            ? `It opened with ${tactic}${because(moment.why)}.`
            : `At ${at(tick)} it switched to ${tactic}${because(moment.why)}.`,
        );
        plays += 1;
        break;
      }
      case 'spent':
        failed.set(moment.sector, (failed.get(moment.sector) ?? 0) + 1);
        break;
      case 'shifted':
        if (plays > 0 && shifts < SHIFTS) lines.push(`At ${at(tick)} it moved a push from ${name(moment.from)} to ${name(moment.to)}.`);
        shifts += 1;
        break;
      default:
        break;
    }
  }
  if (plays === 0) return [];
  if (plays === 1) lines[0] = lines[0]!.replace('It opened with', 'It fought with').replace(/( because|\.)/, ' throughout$1');
  if (failed.size > 0) {
    const where = [...failed].map(([sector, n]) => (n > 1 ? `${name(sector)} ${times(n)}` : name(sector)));
    const pushes = [...failed.values()].reduce((a, b) => a + b, 0) === 1 ? 'Its push' : 'Its pushes';
    lines.push(`${pushes} failed at ${listText(where)}.`);
  }
  return lines;
}
