// A mortar set up on the ground beside its gunner: where its baseplate, tube and bipod go.
// Pure, so it's tested without Pixi; MountLayer draws it.
import type { Vec2 } from '../bridge/protocol';
import type { Mount } from '../bridge/snapshot';

/** Sizes, m: how far ahead of the gunner the baseplate sits, its radius, the tube's length
 * (half of it while it's being set up), and the bipod's reach. */
export const MOUNT_M = { ahead: 1, plate: 0.6, tube: 1.5, legs: 0.55 } as const;
/** How strongly a mortar still being set up is drawn. */
export const SETTING_UP_ALPHA = 0.45;

export type MortarParts = {
  plate: { center: Vec2; radius: number };
  tube: { from: Vec2; to: Vec2 };
  /** The bipod's two legs, from partway up the tube to the ground on either side. */
  legs: [{ from: Vec2; to: Vec2 }, { from: Vec2; to: Vec2 }];
  alpha: number;
};

/** The mortar of a gunner at `at` whose weapon points along `bearing` (rad), or nothing
 * when it isn't set up at all. */
export function mortarParts(at: Vec2, bearing: number, mount: Mount): MortarParts | undefined {
  if (mount === 'none') return undefined;
  const dir = { x: Math.cos(bearing), y: Math.sin(bearing) };
  const side = { x: -dir.y, y: dir.x };
  const along = (from: Vec2, d: number): Vec2 => ({ x: from.x + dir.x * d, y: from.y + dir.y * d });
  const center = along(at, MOUNT_M.ahead);
  const length = mount === 'setUp' ? MOUNT_M.tube : MOUNT_M.tube / 2;
  const knee = along(center, length * 0.6);
  const foot = (s: number): Vec2 => ({ x: knee.x + side.x * s * MOUNT_M.legs, y: knee.y + side.y * s * MOUNT_M.legs });
  return {
    plate: { center, radius: MOUNT_M.plate },
    tube: { from: center, to: along(center, length) },
    legs: [
      { from: knee, to: foot(1) },
      { from: knee, to: foot(-1) },
    ],
    alpha: mount === 'setUp' ? 1 : SETTING_UP_ALPHA,
  };
}
