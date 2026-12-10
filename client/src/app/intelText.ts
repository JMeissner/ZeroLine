// The radio chatter: one short line per report of the enemy commander's. What it plans
// is told plainly (`Enemy massing opposite Old town`); what it feels comes as an intercepted
// shout, in quotes, a few ways each so the radio doesn't repeat itself.
import type { MapDef, Report, Why } from '../bridge/protocol';

/** The line for `report`; `pick` (the tick) chooses among a kind's wordings. */
export function intelText(report: Report, map: MapDef, pick = 0): string {
  const name = (sector: number) => map.sectors[sector]?.name ?? `Sector ${sector}`;
  const one = (lines: string[], sector = 0) => lines[(pick + sector) % lines.length] ?? '';
  switch (report.kind) {
    case 'probing':
      return `Enemy probing ${name(report.sector)}`;
    case 'massing':
      return `Enemy ${report.armor ? 'armor ' : ''}massing opposite ${name(report.sector)}`;
    case 'attacking':
      return `Enemy attacking ${name(report.sector)}`;
    case 'reserveCommitted':
      return `Enemy reserves moving up to ${name(report.sector)}`;
    case 'column': {
      const entry = map.entries[report.entry]?.name ?? `entry ${report.entry}`;
      return one([`Enemy column coming in on ${entry}`, `Enemy reinforcements heading for ${entry}`], report.entry);
    }
    case 'fixing':
      return one([`Enemy fire pinning ${name(report.sector)}`, `Enemy fixing ${name(report.sector)}`], report.sector);
    case 'bypassing':
      return one(
        [`Enemy vehicles racing past toward ${name(report.sector)}`, `Enemy armor bypassing toward ${name(report.sector)}`],
        report.sector,
      );
    case 'sieging':
      return one(
        [`Enemy shelling ${name(report.sector)} ahead of an attack`, `Enemy digging in opposite ${name(report.sector)}`],
        report.sector,
      );
    case 'infiltrating':
      return one([`Enemy patrol slipping through ${name(report.through)}`, `Movement in the cover at ${name(report.through)}`], report.through);
    case 'regrouping':
      return one(
        [
          `"Attack on ${name(report.sector)} failed! We need to try something new!"`,
          `"Fall back from ${name(report.sector)}, regroup!"`,
          `"${name(report.sector)} is a meat grinder. Pull back!"`,
        ],
        report.sector,
      );
    case 'avoiding':
      return one(
        [`"${name(report.sector)} costs too much. Find another way in!"`, `"Not ${name(report.sector)} again. Try elsewhere!"`],
        report.sector,
      );
    case 'shifting':
      return one(
        [`"They're reinforcing ${name(report.from)}! Shift to ${name(report.to)}!"`, `"${name(report.from)} is too strong now. Over to ${name(report.to)}!"`],
        report.to,
      );
    case 'exploiting':
      return one(
        [`"They're breaking! Push on to ${name(report.sector)}, don't stop!"`, `"Keep going, straight on to ${name(report.sector)}!"`],
        report.sector,
      );
    case 'changing':
      return one(CHANGING[report.why]);
  }
}

/** A change of plan, by why: never the doctrine's name (its own reports show it). */
const CHANGING: Record<Why, string[]> = {
  plan: ['"New orders from command. Move!"', '"Phase two. Everyone up!"'],
  habit: ['"New plan, everyone!"', '"Change of orders. Listen up!"'],
  armor: ['"Tanks up front, let them lead!"', '"Armor first, infantry behind!"'],
  antiTank: ['"Their AT is everywhere. Infantry first!"', '"Keep the vehicles back, they have rockets!"'],
  mg: ['"Their guns own the open ground. Find another way!"', '"Stay out of those MG lanes!"'],
  shelled: ['"We\'re being shelled to pieces! Change of plan!"', '"Their guns have us. Do it differently!"'],
  setbacks: ['"That failed. We need to try something new!"', '"Too many losses. Change of plan!"'],
  artillery: ['"Guns are ready. Soften them up first!"', '"Wait for the barrage, then go!"'],
  wide: ['"Hit them everywhere at once!"', '"Spread out, all along the line!"'],
  change: ['"Enough of that. New plan!"', '"They know our game. Switch it up!"'],
};
