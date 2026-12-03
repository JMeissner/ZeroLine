// The starter mission a map without missions of its own is played with (the map editor's
// Test play), made by the simulation's `setup::starter` from `content/missions/starter.json`.
// Loads sim.wasm on this thread, once, only when a map needs it.
import init, { starterMission } from '../generated/sim-wasm/sim_wasm';
import type { MapDef, MissionSetup, StarterTemplate } from '../generated/sim-wasm/sim_wasm';

export type { StarterTemplate };

let loading: Promise<unknown> | undefined;

export async function starter(map: MapDef, template: StarterTemplate): Promise<MissionSetup> {
  loading ??= init();
  await loading;
  return starterMission(map, template);
}
