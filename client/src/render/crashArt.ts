// A downed aircraft's wreck, broken apart (plan M19): its body with pieces missing, and 2–3
// of them lying a few meters off, in one texture per look and variant. The bomber: a wing
// gone and its cockpit bent askew, the wing and a wheel nearby. The drone: one wing and its
// tail broken off beside it. The helicopter (plan M22): its body burnt open, the tail boom
// snapped off beside it and its rotor's blades thrown about. Each variant lays the pieces out differently (the second is the
// first mirrored), so two wrecks don't look the same. The geometry is pure, so it's tested
// without Pixi; `crashArt` draws it.
import { Graphics, Rectangle } from 'pixi.js';
import type { AircraftLook } from './aircraft';
import type { Art } from './unitArt';

/** The wrecks a crash leaves: a plane's, a drone's, or a helicopter's. */
export type CrashLook = 'bomber' | 'drone' | 'helicopter';

/** The wreck an aircraft drawn as `look` leaves: a plane's (a jet, the AWACS, the transport
 * plane), a drone's, a helicopter's, or none for a missile or a loitering munition (it just breaks up). */
export function crashLookOf(look: AircraftLook): CrashLook | undefined {
  switch (look) {
    case 'bomber':
    case 'attack':
    case 'awacs':
    case 'fighter':
    case 'cargo':
      return 'bomber';
    case 'gunship':
    case 'transport':
      return 'helicopter';
    case 'drone':
      return 'drone';
    case 'missile':
    case 'loiter':
      return undefined;
  }
}

/** How many ways each wreck can lie. */
export const CRASH_VARIANTS = 3;

/** One piece: an outline in the look's box (nose to +x), and whether it's a dark part (a
 * wheel, a burnt shard) rather than the airframe. */
export type Piece = { poly: number[]; dark: boolean };

/** A wreck's pieces, in a `box`-unit square. */
export type CrashShape = { box: number; pieces: Piece[] };

/** Which way a wreck at `at` lies: the same spot always the same. */
export function crashVariant(at: { x: number; y: number }): number {
  const h = (Math.imul(Math.floor(at.x), 73856093) ^ Math.imul(Math.floor(at.y), 19349663)) >>> 0;
  return h % CRASH_VARIANTS;
}

/** `look`'s wreck in variant `variant` (taken modulo the variants). */
export function crashShape(look: CrashLook, variant: number): CrashShape {
  const v = ((variant % CRASH_VARIANTS) + CRASH_VARIANTS) % CRASH_VARIANTS;
  const shape = SHAPES[look](v === 2);
  return v === 1 ? { box: shape.box, pieces: shape.pieces.map((p) => ({ ...p, poly: mirror(p.poly, shape.box) })) } : shape;
}

/** The bomber after an F-15 (`bomberArt`'s 40-unit box), broken: the nose bent askew off
 * the body, the upper wing torn off at a jagged stub, the lower one still on; the lost wing,
 * a wheel and a shard lie off it (`apart`: laid out the other way). */
function bomber(apart: boolean): CrashShape {
  const pieces: Piece[] = [
    // The body, from its torn front back to the tail.
    { poly: [31, 18.1, 30.2, 19.1, 31.4, 20.2, 30.3, 21.1, 31, 21.9, 8, 22.6, 3, 22, 3, 18, 8, 17.4], dark: false },
    // The nose and cockpit, bent askew at the tear.
    { poly: turn([39, 20, 33, 18.2, 31, 18.1, 31, 21.9, 33, 21.8], 0.38, 31, 20, 0.8, 0.9), dark: false },
    // The lower wing, still on; the upper one's jagged stub.
    { poly: [25, 22.4, 15, 35, 11, 35, 9.5, 22.4], dark: false },
    { poly: [25, 17.6, 22.6, 14.6, 21, 16, 18.4, 13.6, 16.8, 15.4, 9.5, 17.6], dark: false },
    // The tailplanes and the two fins.
    { poly: [8, 17.6, 3, 11, 1, 11, 2.5, 17.6], dark: false },
    { poly: [8, 22.4, 3, 29, 1, 29, 2.5, 22.4], dark: false },
    { poly: [3, 16.2, 9, 16.2, 9, 17.6, 3, 17.6], dark: false },
    { poly: [3, 22.4, 9, 22.4, 9, 23.8, 3, 23.8], dark: false },
  ];
  // The lost wing, from its tear out to its clipped tip.
  const wing = [22.6, 14.6, 15, 5, 11, 5, 16.8, 15.4, 18.4, 13.6, 21, 16];
  const wheel = [0, 0, 3.4, 0, 3.4, 1.8, 0, 1.8];
  const shard = [0, 0, 2.6, 0.8, 0.6, 2.2];
  if (apart) {
    pieces.push({ poly: turn(wing, -0.7, 18, 11, 12, -7.5), dark: false });
    pieces.push({ poly: turn(wheel, 0.9, 1.7, 0.9, 5, 31), dark: true });
    pieces.push({ poly: turn(shard, 2.1, 1, 1, 36, 30), dark: true });
  } else {
    pieces.push({ poly: turn(wing, 0.95, 18, 11, -6, -5), dark: false });
    pieces.push({ poly: turn(wheel, -0.5, 1.7, 0.9, 31, 32), dark: true });
    pieces.push({ poly: turn(shard, 0.6, 1, 1, 34, 6), dark: true });
  }
  return { box: 40, pieces };
}

/** The drone (`droneArt`'s 22-unit box), broken: its body short of its tail, the lower wing
 * on with a stub of the upper; the upper wing and the tail lie off it. */
function drone(apart: boolean): CrashShape {
  const pieces: Piece[] = [
    { poly: [5.4, 10, 20, 10, 20, 12, 5.4, 12, 6, 11], dark: false },
    { poly: [10.5, 21, 10.5, 8.2, 11.6, 9, 12.3, 7.6, 13.1, 8.4, 13.1, 21], dark: false },
  ];
  const wing = [10.5, 1, 13.1, 1, 13.1, 8.4, 12.3, 7.6, 11.6, 9, 10.5, 8.2];
  const tail = [5.4, 10, 1.4, 6, 0.6, 6.8, 4, 11, 0.6, 15.2, 1.4, 16, 5.4, 12, 6, 11];
  if (apart) {
    pieces.push({ poly: turn(wing, 1.25, 11.8, 5, 6.5, -1.5), dark: false });
    pieces.push({ poly: turn(tail, -0.8, 3.4, 11, 14.5, 4.5), dark: false });
  } else {
    pieces.push({ poly: turn(wing, -1.1, 11.8, 5, -6.5, -1), dark: false });
    pieces.push({ poly: turn(tail, 0.6, 3.4, 11, 0.5, 7.5), dark: false });
  }
  return { box: 22, pieces };
}

/** A helicopter in `gunshipArt`'s 40-unit box, broken: its body split open at the cabin, the
 * boom snapped off beside it, three blades of its rotor and a shard thrown about. */
function helicopter(apart: boolean): CrashShape {
  const boom = [15, 18.6, 13.4, 19.6, 15, 20.3, 13.8, 21.4, 2, 20.8, 1, 23.5, 0, 23.5, 0.6, 19.2];
  const blade = [0, 0, 13, 0.3, 13, 1.5, 0, 1.6];
  const shard = [0, 0, 3, 1, 1.2, 2.8];
  const lay = apart ? { boom: 0.8, blades: [0.5, 2.4, -1.2] } : { boom: -0.55, blades: [-0.3, 1.5, 3.4] };
  const around = [
    [25, 6],
    [8, 31],
    [27, 31],
  ] as const;
  return {
    box: 40,
    pieces: [
      { poly: [36, 20, 34, 17.6, 29, 16.4, 25, 17.2, 23.6, 15.8, 19, 16.4, 16.2, 18.4, 17.4, 20.2, 16, 22, 20, 23.4, 24.4, 22.6, 26, 24, 33, 22.8], dark: false },
      { poly: [30, 18.4, 25, 18, 21, 19.2, 22, 21.6, 27, 21.4], dark: true },
      { poly: turn(boom, lay.boom, 8, 20, 0, apart ? 7 : -5), dark: false },
      ...around.map(([x, y], i) => ({ poly: turn(blade, lay.blades[i]!, 6.5, 0.8, x - 6.5, y - 0.8), dark: true })),
      { poly: turn(shard, apart ? 1.4 : 0.4, 1.5, 1.4, 33, apart ? 8 : 29), dark: true },
    ],
  };
}

const SHAPES: Record<CrashLook, (apart: boolean) => CrashShape> = { bomber, drone, helicopter };

/** `poly` turned by `angle` (rad) about (`cx`, `cy`), then moved by (`dx`, `dy`). */
function turn(poly: readonly number[], angle: number, cx: number, cy: number, dx: number, dy: number): number[] {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const out: number[] = [];
  for (let i = 0; i + 1 < poly.length; i += 2) {
    const [x, y] = [poly[i]! - cx, poly[i + 1]! - cy];
    out.push(cx + x * c - y * s + dx, cy + x * s + y * c + dy);
  }
  return out;
}

/** `poly` mirrored across the box's middle line (y ↦ box − y). */
function mirror(poly: readonly number[], box: number): number[] {
  return poly.map((v, i) => (i % 2 === 1 ? box - v : v));
}

/** The wreck drawn `size` px across (its box), the airframe in `metal`, the dark parts in
 * `dark`. */
export function crashArt(look: CrashLook, variant: number, size: number, metal: number, dark: number): Art {
  const { box, pieces } = crashShape(look, variant);
  const g = new Graphics();
  g.scaleTransform(size / box, size / box);
  for (const p of pieces) g.poly(p.poly).fill(p.dark ? dark : metal);
  return { g, frame: new Rectangle(0, 0, size, size) };
}
