// The debrief's marks on the frozen field (plan M10, Decision 9), from the result's moments:
// the player's squads that broke (a ring) or were destroyed (a cross) where it happened, with
// the time; the sectors the enemy took, numbered in order; each push as an arrow from where
// it gathered to the sector it named, with the report's time; the enemy's strikes as faint
// circles. Pure: no Pixi here.
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, MissionResult, Vec2 } from '../bridge/protocol';
import { labelCells } from './labels';
import { nearestCellOf } from './intel';

export type DebriefMark =
  | { kind: 'broke' | 'destroyed'; at: Vec2; label: string }
  | { kind: 'lost'; at: Vec2; label: string }
  | { kind: 'push'; from: Vec2; to: Vec2; label: string }
  | { kind: 'strike'; at: Vec2 };

const TICKS_PER_SECOND = 20;

/** `3:05`. */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** The marks of `result` for `player` (`defender` in the slice), in the record's order. */
export function debriefMarks(
  result: MissionResult,
  map: MapDef,
  sectors: Grid<number>,
  player: 'defender' | 'attacker' = 'defender',
): DebriefMark[] {
  const time = (tick: number) => clock((tick - result.since) / TICKS_PER_SECOND);
  const labels = labelCells(sectors, map.sectors.length);
  const center = (sector: number): Vec2 | undefined => {
    const cell = labels[sector];
    return cell && { x: (cell.x + 0.5) * map.cellSize, y: (cell.y + 0.5) * map.cellSize };
  };
  const marks: DebriefMark[] = [];
  let lost = 0;
  for (const { tick, moment } of result.moments) {
    switch (moment.kind) {
      case 'squadBroke':
      case 'squadDestroyed':
        if (moment.side === player) {
          const kind = moment.kind === 'squadBroke' ? 'broke' : 'destroyed';
          marks.push({ kind, at: moment.at, label: time(tick) });
        }
        break;
      case 'sectorTaken': {
        const at = moment.by !== player ? center(moment.sector) : undefined;
        if (at) marks.push({ kind: 'lost', at, label: `${++lost} · ${time(tick)}` });
        break;
      }
      case 'massing': {
        const to = nearestCellOf(sectors, moment.sector, moment.at, map.cellSize);
        if (to) marks.push({ kind: 'push', from: moment.at, to, label: time(tick) });
        break;
      }
      case 'strike':
        if (moment.side !== player) marks.push({ kind: 'strike', at: moment.at });
        break;
      case 'attacking':
      case 'wired':
      case 'blown':
      case 'wave':
        break;
    }
  }
  return marks;
}
