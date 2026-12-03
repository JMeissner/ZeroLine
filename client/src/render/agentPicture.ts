// What the agent layers (dots, markers, vehicles) draw from, worked out once per frame:
// every agent's position between its last two snapshots, and each squad slot's body (its
// unit's look and radius) once per snapshot. Whichever layer asks first computes it.
import type { Catalog, CatalogUnit } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { interpolate } from './interpolate';
import { type Body, bodiesBySlot, PLAIN } from './unitLooks';

/** The smallest drawn size of one agent, in meters, so soldiers stay visible. */
export const MIN_DOT_METERS = 0.9;

const UNKNOWN: Body = { look: PLAIN, radius: 0 };

/** A dot's diameter for a body radius, m. */
export function dotMeters(radius: number): number {
  return Math.max(MIN_DOT_METERS, 2 * radius);
}

/** The diameter of the dot `AgentLayer` draws for a body, m: none for a vehicle (its hull
 * is drawn instead), the body's for anything else, a vehicle without a look included. */
export function drawnDotMeters(body: Body): number {
  return body.look.kind === 'vehicle' ? 0 : dotMeters(body.radius);
}

export class AgentPicture {
  /** x, y per agent, interpolated (length ≥ 2 × agent count). */
  positions = new Float32Array(0);
  private units: readonly CatalogUnit[] = [];
  private bodies = new Map<number, Body>();
  private bodiesFor: Snapshot | undefined;
  private positionsFor: { snapshot: Snapshot; alpha: number } | undefined;

  /** Units come from the catalog (by index). */
  setCatalog(catalog: Catalog): void {
    this.units = catalog.units;
    this.bodiesFor = undefined;
  }

  /** Brings the picture to this frame; a no-op when it's already there. */
  update(snapshot: Snapshot, alpha: number): void {
    const at = this.positionsFor;
    if (at?.snapshot !== snapshot || at.alpha !== alpha) {
      if (this.positions.length < 2 * snapshot.agentCount) this.positions = new Float32Array(2 * snapshot.agentCount);
      interpolate(snapshot, alpha, this.positions);
      this.positionsFor = { snapshot, alpha };
    }
    if (this.bodiesFor !== snapshot) {
      this.bodies = bodiesBySlot(snapshot.squads, this.units);
      this.bodiesFor = snapshot;
    }
  }

  /** The body of a squad slot's agents: a plain dot for a squad the snapshot doesn't list. */
  body(slot: number): Body {
    return this.bodies.get(slot) ?? UNKNOWN;
  }
}
