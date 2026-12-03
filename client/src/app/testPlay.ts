// The mission the map editor's Test play opens (`?map=<name>` on a map without missions of
// its own): built from `content/debug/test-play.json` and the map. The attacker holds the
// sectors its entries lie in (unless that's every sector), the defender the rest and
// deploys there; every wave comes in at every entry.
import { decodeSectors } from '../bridge/mapGrid';
import type { MapDef, MissionSetup, Vec2 } from '../bridge/protocol';

export const TEST_PLAY = 'test-play';

export type TestPlayTemplate = {
  briefing: { name: string; text: string };
  budget: number;
  units: string[];
  structures: string[];
  /** The enemy commander's (`content/doctrines.json`): it gives the waves their orders. */
  doctrine: string;
  /** Seconds between waves. */
  interval: number;
  /** Per wave, the groups each entry sends. */
  waves: { unit: string; count: number }[][];
  abilities: NonNullable<MissionSetup['abilities']>;
};

export function testPlayMission(map: MapDef, template: TestPlayTemplate): MissionSetup {
  const grid = decodeSectors(map);
  const sectorAt = (p: Vec2): number | undefined => {
    const x = Math.min(map.width - 1, Math.max(0, Math.floor(p.x / map.cellSize)));
    const y = Math.min(map.height - 1, Math.max(0, Math.floor(p.y / map.cellSize)));
    return grid.cells[y * map.width + x];
  };
  const entered = new Set(map.entries.map((e) => sectorAt(e.at)).filter((s) => s !== undefined));
  const attacker = entered.size < map.sectors.length ? map.sectors.filter((_, i) => entered.has(i)) : [];
  const defender = map.sectors.filter((s) => !attacker.includes(s));
  const names = (sectors: typeof map.sectors) => sectors.map((s) => s.name);
  const defenderNames = names(defender);

  // Homes: the attacker's first entry; the defender's rally point farthest from it.
  const firstEntry = map.entries[0]?.at ?? { x: (map.width * map.cellSize) / 2, y: (map.height * map.cellSize) / 2 };
  const own = map.rallyPoints.filter((r) => {
    const s = sectorAt(r.at);
    return s !== undefined && defenderNames.includes(map.sectors[s]?.name ?? '');
  });
  const far = [...own].sort((a, b) => dist(b.at, firstEntry) - dist(a.at, firstEntry))[0];
  return {
    player: 'defender',
    briefing: template.briefing,
    home: { defender: far?.at ?? map.rallyPoints[0]?.at ?? firstEntry, attacker: firstEntry },
    territory: { defender: defenderNames, attacker: names(attacker) },
    attack: {
      doctrine: template.doctrine,
      interval: template.interval,
      waves: template.waves.map((groups) => ({ groups: map.entries.flatMap((e) => groups.map((g) => ({ unit: g.unit, count: g.count, from: e.name }))) })),
    },
    abilities: template.abilities,
    start: { kind: 'prep', budget: template.budget, deploy: defenderNames, units: template.units, structures: template.structures },
  };
}

function dist(a: Vec2, b: Vec2): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
}
