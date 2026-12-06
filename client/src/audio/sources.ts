// What hums on the map, from the snapshot: every squad as `unit:<id>` at its middle, every
// strike in flight as `strike:<ability id>` at its target, every effect as `effect:<kind>`.
// The bank's loops pick the ones that sound (`unit:apc`, `strike:recon_drone`); the rest
// are silent.
import type { Snapshot } from '../bridge/snapshot';
import type { LoopSource } from './mixer';

export function loopSources(snapshot: Snapshot, units: readonly string[], abilities: readonly string[]): LoopSource[] {
  const out: LoopSource[] = [];
  for (const squad of snapshot.squads) {
    const id = units[squad.unit];
    if (id && squad.alive > 0) out.push({ key: `unit:${id}`, at: squad.centroid });
  }
  for (const strike of snapshot.strikes) {
    const id = abilities[strike.def];
    if (id && strike.endInTicks > 0) out.push({ key: `strike:${id}`, at: strike.to });
  }
  for (const effect of snapshot.effects) {
    if (effect.endInTicks > 0) out.push({ key: `effect:${effect.kind}`, at: effect.at });
  }
  return out;
}
