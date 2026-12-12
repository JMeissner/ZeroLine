// What moves on a helicopter (plan M22): its rotors, turning over a translucent disc, and how
// high it's drawn above its shadow: a transport on the ground sinks onto it. Pure, so it's
// tested without Pixi; `FlightLayer` draws it.
import type { Vec2 } from '../bridge/protocol';
import type { AircraftLook } from './aircraft';

/** A rotor, in shares of its aircraft's length: how far ahead of the middle its hub is, its
 * radius, its blades, and which way it turns. */
export type Rotor = { at: number; radius: number; blades: number; turn: 1 | -1 };

/** Each helicopter's rotors: the gunship's one, the transport's two, turning against each
 * other. */
const ROTORS: Partial<Record<AircraftLook, readonly Rotor[]>> = {
  gunship: [{ at: 0.08, radius: 0.46, blades: 4, turn: 1 }],
  transport: [
    { at: 0.3, radius: 0.34, blades: 3, turn: 1 },
    { at: -0.3, radius: 0.34, blades: 3, turn: -1 },
  ],
};

export function rotorsOf(look: AircraftLook): readonly Rotor[] {
  return ROTORS[look] ?? [];
}

/** A rotor turns this often a second: slow enough to see its blades. */
const TURNS_PER_S = 2.4;

/** Each blade from hub to tip at `nowMs`, for a helicopter `size` m long at `at` heading
 * `heading` (rad). */
export function bladesAt(rotor: Rotor, at: Vec2, heading: number, size: number, nowMs: number): { hub: Vec2; tips: Vec2[]; radius: number } {
  const hub = { x: at.x + Math.cos(heading) * rotor.at * size, y: at.y + Math.sin(heading) * rotor.at * size };
  const radius = rotor.radius * size;
  const spin = heading + rotor.turn * (nowMs / 1000) * TURNS_PER_S * 2 * Math.PI;
  const tips = Array.from({ length: rotor.blades }, (_, i) => {
    const a = spin + (i / rotor.blades) * 2 * Math.PI;
    return { x: hub.x + Math.cos(a) * radius, y: hub.y + Math.sin(a) * radius };
  });
  return { hub, tips, radius };
}

/** A helicopter that moved less than this between two snapshots stands still, m. */
const STILL_M = 0.01;
/** How high one on the ground is still drawn (its body is off it), and how quickly it gets
 * there and back, ms. */
export const GROUND_HEIGHT = 0.12;
const SINK_MS = 450;

/** How high each aircraft is drawn over its shadow, 0–1: a transport that stands still comes
 * down, and goes up again as it leaves. Everything else stays up. */
export class Heights {
  private readonly heights = new Map<string, number>();
  private lastMs: number | undefined;

  /** The frame at `nowMs`: the aircraft there are. Forgets the others. */
  frame(nowMs: number, keys: ReadonlySet<string>): number {
    const dt = this.lastMs === undefined ? 0 : Math.min(100, Math.max(0, nowMs - this.lastMs));
    this.lastMs = nowMs;
    for (const key of [...this.heights.keys()]) if (!keys.has(key)) this.heights.delete(key);
    return dt;
  }

  /** Aircraft `key`'s height, `dt` ms after its last, having moved `moved` m. */
  of(key: string, look: AircraftLook, moved: number, dt: number): number {
    if (look !== 'transport') return 1;
    const to = moved < STILL_M ? GROUND_HEIGHT : 1;
    const from = this.heights.get(key) ?? 1;
    const height = to + (from - to) * Math.exp(-dt / SINK_MS);
    this.heights.set(key, height);
    return height;
  }
}
