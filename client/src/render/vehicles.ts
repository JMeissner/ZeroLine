// A vehicle's pose: its hull turned by its heading, its turret turned by its bearing (both
// from the snapshot's facing word), and their sizes from its body. Pure, so it's tested
// without Pixi.
import { bearingOf, headingOf } from '../bridge/snapshot';
import type { HullLook, TurretLook } from './unitLooks';

/** The placeholder textures' sizes, px: the hull's length, and the turret ring's radius. */
export const HULL_PX = 64;
export const TURRET_RING_PX = 16;
/** The turret's barrel reaches this many ring radii ahead of its pivot. */
export const BARREL_RINGS = 2.2;

export type VehiclePose = {
  /** Rotation (rad) and scale (px → m) of the hull, drawn at the agent's position. */
  hull: { rotation: number; scale: number };
  /** The turret's offset from the hull's middle (m), rotation and scale. */
  turret: { x: number; y: number; rotation: number; scale: number } | undefined;
};

/** The pose of a vehicle of `radius` (m) whose facing word is `facing`. */
export function vehiclePose(facing: number, radius: number, hull: HullLook, turret: TurretLook | undefined): VehiclePose {
  const heading = headingOf(facing);
  const length = 2 * radius;
  return {
    hull: { rotation: heading, scale: length / HULL_PX },
    turret: turret && {
      x: Math.cos(heading) * turret.pivot * length,
      y: Math.sin(heading) * turret.pivot * length,
      rotation: bearingOf(facing),
      scale: (turret.size * hull.width * length) / (2 * TURRET_RING_PX),
    },
  };
}
