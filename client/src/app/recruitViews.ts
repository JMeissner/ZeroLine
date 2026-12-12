// The units the player can buy during the assault (plan M24), as the Recruit panel shows
// them: the prep palette's items, with their cooldown and why one can't be bought. The words
// are the sim's (`orders/recruit.rs`), which checks the same things in the same order.
import type { Catalog } from '../bridge/protocol';
import { Side, type Snapshot } from '../bridge/snapshot';
import type { PaletteItem, RecruitItem } from '../state/store';
import { TICKS_PER_SECOND } from './battleViews';

/** Whether the structure `def` (an index into the catalog's) is a base squads come from. */
export function isBase(def: number, catalog: Catalog): boolean {
  return catalog.structures[def]?.base !== undefined;
}

/** Each of `units` (the mission's palette) as it can be bought now. */
export function recruitItems(units: readonly PaletteItem[], snapshot: Snapshot, catalog: Catalog): RecruitItem[] {
  const player = catalog.mission.player === 'attacker' ? Side.Attacker : Side.Defender;
  const own = snapshot.squads.filter((s) => s.side === player).length;
  const post = snapshot.structures.some((s) => s.side === player && isBase(s.def, catalog));
  const most = catalog.mission.maxSquads;
  return snapshot.recruits.flatMap((r): RecruitItem[] => {
    const item = units.find((u) => u.index === r.unit);
    if (!item) return [];
    const limit = item.limit && { most: item.limit.most, have: r.standing };
    let blocked: string | undefined;
    if (!post) blocked = 'No command post';
    else if (limit && limit.have >= limit.most) blocked = `${item.name} limit reached (${limit.most})`;
    else if (own >= most) blocked = `At most ${most} squads at once`;
    else if (item.cost > snapshot.supplies.left) blocked = `Not enough Supplies: needs ${item.cost}, ${snapshot.supplies.left} left`;
    return [
      {
        ...item,
        ...(limit ? { limit } : {}),
        readySeconds: Math.ceil(r.readyInTicks / TICKS_PER_SECOND),
        cooldown: catalog.units[r.unit]?.recruitCooldown ?? 0,
        blocked,
      },
    ];
  });
}
