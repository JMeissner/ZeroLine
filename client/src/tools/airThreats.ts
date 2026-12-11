// The known enemy AA an air ability flies into (plan M19): while one is aimed, each enemy
// squad the player sees whose weapon reaches the aircraft's altitude is ringed where it
// reaches (its cued range if a seen enemy radar covers it), and the stretches of the way in
// inside a ring are marked. Pure, so it's tested without Pixi.
import type { Catalog, Vec2 } from '../bridge/protocol';
import type { Side, SquadView, StructureView } from '../bridge/snapshot';
import { airReach, covered, groundReach, radarsOf } from '../content/reach';

/** One known enemy AA squad: where it is, and how far out on the ground it reaches an
 * aircraft at the ability's altitude, m. */
export type AirThreat = { at: Vec2; radius: number };

/** The flying ability's altitude, m: its carrier's; none for an ability nothing flies. */
export function carrierAltitude(catalog: Catalog, ability: number): number | undefined {
  const carrier = catalog.abilities[ability]?.carrier;
  return carrier ? catalog.aircraft[carrier.aircraft]?.altitude : undefined;
}

/** The enemy AA the player sees that reaches an aircraft `altitude` m up. */
export function knownThreats(
  squads: readonly SquadView[],
  structures: readonly StructureView[],
  catalog: Catalog,
  player: Side,
  cellSize: number,
  altitude: number,
): AirThreat[] {
  const out: AirThreat[] = [];
  const enemy = (1 - player) as Side;
  const radars = radarsOf(structures, catalog, enemy, cellSize);
  for (const s of squads) {
    if (s.side === player) continue;
    const reach = airReach(catalog, s.unit);
    if (!reach) continue;
    const slant = reach.cued > reach.range && covered(radars, s.centroid) ? reach.cued : reach.range;
    const radius = groundReach(slant, reach.ceiling, altitude);
    if (radius !== undefined) out.push({ at: s.centroid, radius });
  }
  return out;
}

/** The stretches of `path` inside any of `threats`, each a run of points `step` m apart
 * (its ends exact to within `step`). */
export function exposedSpans(path: readonly Vec2[], threats: readonly AirThreat[], step = 4): Vec2[][] {
  if (threats.length === 0 || path.length < 2) return [];
  const inside = (p: Vec2) => threats.some((t) => (t.at.x - p.x) ** 2 + (t.at.y - p.y) ** 2 <= t.radius * t.radius);
  const out: Vec2[][] = [];
  let run: Vec2[] | undefined;
  for (let i = 0; i + 1 < path.length; i++) {
    const a = path[i]!;
    const b = path[i + 1]!;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const n = Math.max(1, Math.ceil(length / step));
    for (let k = i === 0 ? 0 : 1; k <= n; k++) {
      const p = { x: a.x + ((b.x - a.x) * k) / n, y: a.y + ((b.y - a.y) * k) / n };
      if (inside(p)) {
        run ??= [];
        run.push(p);
      } else if (run) {
        if (run.length > 1) out.push(run);
        run = undefined;
      }
    }
  }
  if (run && run.length > 1) out.push(run);
  return out;
}
