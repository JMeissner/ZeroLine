// Shots aren't played one by one: thousands of soldiers fire every second. Each frame they
// are grouped by weapon, side and a cell of the screen; the loudest few groups are heard as
// single reports, and every shot feeds the level of a looping background firefight.
import type { Vec2 } from '../bridge/protocol';
import type { FirefightDef, SpaceDef } from './bank';
import type { Side } from './cues';
import { place, type Placement, type View } from './space';

export type ShotEvent = { from: Vec2; weapon: number; side: Side };

export type ShotGroup = {
  /** Weapon, side and cell: a group keeps its key from frame to frame while it fires. */
  key: string;
  weapon: number;
  side: Side;
  count: number;
  /** Its first shot's muzzle (m). */
  at: Vec2;
  placement: Placement;
};

/** Cells this wide (m) when there's no camera yet. */
const NO_VIEW_CELL = 100;

/** The frame's shots in groups, the loudest first. */
export function groupShots(shots: readonly ShotEvent[], view: View | undefined, fire: FirefightDef, space: SpaceDef): ShotGroup[] {
  const cell = view ? Math.max(view.width / fire.grid, 1) : NO_VIEW_CELL;
  const groups = new Map<string, ShotGroup>();
  for (const shot of shots) {
    const key = `${shot.weapon}:${shot.side}:${Math.floor(shot.from.x / cell)}:${Math.floor(shot.from.y / cell)}`;
    const group = groups.get(key);
    if (group) group.count += 1;
    else groups.set(key, { key, weapon: shot.weapon, side: shot.side, count: 1, at: shot.from, placement: place(shot.from, view, space) });
  }
  return [...groups.values()].sort((a, b) => b.placement.gain - a.placement.gain || b.count - a.count);
}

/** The background firefight: how loud, and where it leans. */
export type FirefightLevel = { gain: number; pan: number; cutoffHz: number };

/**
 * The background firefight's level, smoothed over time: `rate` is weighted shots per sim
 * second, eased towards each frame's. Real time drives the easing, sim time the rate, so a
 * battle at 4x sounds as busy as at 1x, not four times busier.
 */
export class Firefight {
  private rate = 0;
  private pan = 0;
  private cutoffHz: number;

  constructor(
    private readonly fire: FirefightDef,
    space: SpaceDef,
  ) {
    this.cutoffHz = space.clearHz;
  }

  /** Adds a frame's groups, `realSeconds` after the last frame, at `speed` (sim s per real s). */
  add(groups: readonly ShotGroup[], realSeconds: number, speed: number): FirefightLevel {
    let weight = 0;
    let pan = 0;
    let cutoff = 0;
    for (const g of groups) {
      const w = g.count * g.placement.gain;
      weight += w;
      pan += w * g.placement.pan;
      cutoff += w * g.placement.cutoffHz;
    }
    const simSeconds = Math.max(realSeconds * Math.max(speed, 0.01), 1e-3);
    const frameRate = weight / simSeconds;
    const ease = 1 - Math.exp(-realSeconds / Math.max(this.fire.smoothSeconds, 1e-3));
    this.rate += (frameRate - this.rate) * ease;
    if (weight > 0) {
      this.pan += (pan / weight - this.pan) * ease;
      this.cutoffHz += (cutoff / weight - this.cutoffHz) * ease;
    }
    return this.level();
  }

  level(): FirefightLevel {
    // Half way at `shotsForHalf`, never quite full.
    const gain = this.rate / (this.rate + this.fire.shotsForHalf);
    return { gain, pan: this.pan, cutoffHz: this.cutoffHz };
  }

  reset(): void {
    this.rate = 0;
    this.pan = 0;
  }
}
