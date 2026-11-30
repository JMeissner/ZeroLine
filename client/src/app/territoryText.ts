// What the player is told when the front moves: a sector changing hands, a wave arriving.
import type { MapDef, PresentationEvent } from '../bridge/protocol';
import { Side, type Viewer } from '../bridge/snapshot';

/** The side the player reads territory as: the viewer's, or the defender's (the player's)
 * in the debug view of everything. */
export function readerSide(viewer: Viewer): Side {
  return viewer === 'all' ? Side.Defender : viewer;
}

/**
 * `North crossing lost`, `North crossing retaken`, `East fields taken` (as `viewer` reads
 * it), or `Wave 3 arrived`; undefined for any other event. `starting` is each sector's
 * holder at the start of the mission (in map order): taking one of your own back is a
 * retake.
 */
export function newsText(
  event: PresentationEvent,
  map: MapDef,
  viewer: Viewer,
  starting: readonly Side[],
): string | undefined {
  switch (event.kind) {
    case 'sectorTaken': {
      const name = map.sectors[event.sector]?.name ?? `Sector ${event.sector}`;
      const me = readerSide(viewer);
      const by = event.by === 'defender' ? Side.Defender : Side.Attacker;
      if (by !== me) return `${name} lost`;
      return starting[event.sector] === me ? `${name} retaken` : `${name} taken`;
    }
    case 'waveArrived':
      return `Wave ${event.wave + 1} arrived`;
    default:
      return undefined;
  }
}
