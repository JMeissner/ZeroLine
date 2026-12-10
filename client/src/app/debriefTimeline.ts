// The debrief's timeline (plan M11.1, Decision 15): the assault's start, each wave, each
// break (numbered as on the map), each massing report, each switch of the enemy's tactic
// (plan M17), and the end. A static record; it
// doesn't jump a replay.
import type { MapDef, MissionResult } from '../bridge/protocol';
import type { TimelineMark } from '../state/store';
import { countdownText } from '../ui/format';
import { TACTIC_NAME } from './debriefEnemy';

const TICKS_PER_SECOND = 20;

export function timeline(result: MissionResult, map: MapDef, player: 'defender' | 'attacker'): TimelineMark[] {
  const seconds = (tick: number) => Math.max(0, (tick - result.since) / TICKS_PER_SECOND);
  const name = (sector: number) => map.sectors[sector]?.name ?? `Sector ${sector}`;
  const mark = (tick: number, label: string, kind: TimelineMark['kind']): TimelineMark => {
    const at = seconds(tick);
    return { at, time: countdownText(at), label, kind };
  };
  const marks: TimelineMark[] = [mark(result.since, 'Assault', 'start')];
  let broke = 0;
  let opened = false;
  for (const { tick, moment } of result.moments) {
    switch (moment.kind) {
      case 'wave':
        // The first wave comes with the assault's start.
        if (moment.wave > 0) marks.push(mark(tick, `Wave ${moment.wave + 1}`, 'wave'));
        break;
      case 'sectorTaken':
        if (moment.by !== player) marks.push(mark(tick, `${++broke} ${name(moment.sector)}`, 'break'));
        break;
      case 'massing':
        marks.push(mark(tick, `Massing · ${name(moment.sector)}`, 'report'));
        break;
      case 'plays':
        // Its opening isn't a change.
        if (opened) marks.push(mark(tick, `Switch · ${TACTIC_NAME[moment.tactic]}`, 'report'));
        opened = true;
        break;
      default:
        break;
    }
  }
  const end = result.outcome.kind === 'won' ? 'Held' : 'Lost';
  marks.push({ at: result.held, time: countdownText(result.held), label: end, kind: 'end' });
  return marks;
}
