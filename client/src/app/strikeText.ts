// The radio line for a strike: `Enemy artillery on Old town`, the sector being the one under
// the strike's point.
import type { Grid } from '../bridge/mapGrid';
import type { AbilityLook, Catalog, MapDef, Vec2 } from '../bridge/protocol';

/** What each look is called on the radio. */
const NOUN: Record<AbilityLook, string> = {
  shells: 'artillery',
  bombs: 'air strike',
  drone: 'drone',
  rockets: 'rocket strike',
  missile: 'cruise missile',
  awacs: 'AWACS',
  sweep: 'radar sweep',
  loiter: 'loitering munition',
  fighters: 'fighters',
  gunship: 'gunship',
  airlift: 'airlift',
  paratroopers: 'paratroopers',
};

/** The looks that watch an area rather than strike it: `over` it, not `on` it. */
const OVER: ReadonlySet<AbilityLook> = new Set(['drone', 'awacs', 'sweep', 'loiter', 'fighters', 'gunship', 'paratroopers']);

/** The sector (an index into `map.sectors`) under `at`, if it's on the map. */
export function sectorAt(sectors: Grid<number>, cellSize: number, at: Vec2): number | undefined {
  const x = Math.floor(at.x / cellSize);
  const y = Math.floor(at.y / cellSize);
  if (x < 0 || y < 0 || x >= sectors.width || y >= sectors.height) return undefined;
  return sectors.cells[y * sectors.width + x];
}

/** `Enemy artillery on Old town` (`Enemy air strike on …`, `Enemy rocket strike on …`, `Enemy
 * cruise missile on …`, `Enemy drone over …`, `Enemy fighters over …`, `Enemy airlift to …`). */
export function strikeText(ability: number, at: Vec2, catalog: Catalog, map: MapDef, sectors: Grid<number>): string {
  const look = catalog.abilities[ability]?.look ?? 'shells';
  const sector = sectorAt(sectors, map.cellSize, at);
  const place = (sector !== undefined && map.sectors[sector]?.name) || 'the field';
  const to = look === 'airlift' ? 'to' : OVER.has(look) ? 'over' : 'on';
  return `Enemy ${NOUN[look]} ${to} ${place}`;
}
