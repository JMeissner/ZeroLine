// The units' placeholder art, drawn once into textures (plan M11.3): a vehicle's hull and
// turret, white with grey edges so its side's tint colors them as a dot is colored; and a
// plane's and a drone's silhouettes, grey with its side's marks. The battlefield's ability
// buildings are drawn from the same parts (`AssetLayer`). Real art later replaces these, not
// the layers.
import { Graphics, Rectangle } from 'pixi.js';
import { AIRCRAFT } from './palette';
import type { HullLook, TurretLook } from './unitLooks';
import { HULL_PX, TURRET_RING_PX } from './vehicles';

/** The outline drawn round the placeholder hull and turret: grey, so the side's tint
 * darkens it into an edge. */
export const EDGE = 0x5a5a5a;
/** The hull's front band: a lighter grey, tinted into a darker shade of the side. */
export const FRONT_BAND = 0xa8a8a8;
/** The barrel: black, which the side's tint leaves black. */
export const BARREL = 0x161616;
/** A wedge turret's outline, in turret radii around its pivot (+x ahead): a flat back, the
 * sides widening to the cheeks, and the angled front plates meeting at a blunt nose. */
const WEDGE = [-1.0, -0.7, 0.25, -0.9, 1.0, -0.22, 1.0, 0.22, 0.25, 0.9, -1.0, 0.7];
/** The clear border round every texture, px. */
export const MARGIN_PX = 2;

/** One drawing and the frame to cut its texture from. */
export type Art = { g: Graphics; frame: Rectangle };

/** A rounded box with a darker band at the front (+x), so the direction reads even without a
 * turret; a tank's: a body with a chamfered nose, a darker glacis plate at the front and the
 * engine deck's grille at the back; or a gun's carriage: two wheels on an axle ahead of the
 * middle, and its trail legs spread behind to their spades; a truck: a cab and a flat bed;
 * or a Humvee: its wheels at the sides, the hood, windshield, roof and bed.
 * `HULL_PX` long, from `MARGIN_PX`. */
export function hullArt(look: HullLook): Art {
  const w = HULL_PX * look.width;
  const g = new Graphics();
  if (look.kind === 'trail') {
    const axle = MARGIN_PX + HULL_PX * 0.62;
    const [top, bottom, mid] = [MARGIN_PX + 1, MARGIN_PX + w - 1, MARGIN_PX + w / 2];
    const back = MARGIN_PX + 2;
    const legs = [
      [axle, mid - 3, back, top + 2],
      [axle, mid + 3, back, bottom - 2],
    ];
    for (const [x0, y0, x1, y1] of legs) {
      g.moveTo(x0 ?? 0, y0 ?? 0).lineTo(x1 ?? 0, y1 ?? 0).stroke({ width: 5, color: EDGE, cap: 'round' });
      g.moveTo(x0 ?? 0, y0 ?? 0).lineTo(x1 ?? 0, y1 ?? 0).stroke({ width: 3, color: 0xffffff, cap: 'round' });
    }
    g.rect(axle - 2, top + 6, 4, w - 14).fill(EDGE);
    for (const y of [top, bottom - 9]) g.roundRect(axle - 7, y, 14, 9, 3).fill(0xffffff).stroke({ width: 2, color: EDGE });
  } else if (look.kind === 'humvee') {
    // From above, nose to +x: the four wheels showing past the body's sides; the body; the
    // long hood with its grille at the front; the windshield's dark band; the cabin roof;
    // and the short open bed at the back.
    const length = HULL_PX;
    const [x0, top, bottom] = [MARGIN_PX, MARGIN_PX, MARGIN_PX + w];
    const wheel = { length: length * 0.18, depth: 3 };
    for (const at of [0.1, 0.7]) {
      for (const y of [top, bottom - wheel.depth]) g.roundRect(x0 + length * at, y, wheel.length, wheel.depth, 1).fill(EDGE);
    }
    const body = { top: top + 2, height: w - 4 };
    g.roundRect(x0, body.top, length, body.height, w * 0.12).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
    // The hood, front 36 %, a shade darker, its grille slats across the nose.
    g.roundRect(x0 + length * 0.64, body.top + 1.5, length * 0.34, body.height - 3, w * 0.08).fill(FRONT_BAND);
    for (let i = 0; i < 4; i++) g.rect(x0 + length * 0.955, body.top + 3 + i * ((body.height - 6) / 4), 1.6, (body.height - 6) / 4 - 1).fill(EDGE);
    // The windshield, then the cabin roof behind it.
    g.rect(x0 + length * 0.58, body.top + 2.5, length * 0.06, body.height - 5).fill(BARREL);
    g.roundRect(x0 + length * 0.3, body.top + 2.5, length * 0.28, body.height - 5, 2).stroke({ width: 1.5, color: EDGE });
    // The bed: its tailgate and side rails.
    g.rect(x0 + 2, body.top + 2.5, length * 0.26, body.height - 5).stroke({ width: 1.2, color: EDGE });
  } else if (look.kind === 'truck') {
    // The cab at the front (+x), a gap, and the flat bed behind it.
    const cab = HULL_PX * 0.26;
    const bed = HULL_PX * 0.68;
    g.roundRect(MARGIN_PX + HULL_PX - cab, MARGIN_PX + 1, cab, w - 2, w * 0.2)
      .fill(0xffffff)
      .stroke({ width: 2.5, color: EDGE });
    g.rect(MARGIN_PX + HULL_PX - cab * 0.45, MARGIN_PX + 3, cab * 0.3, w - 6).fill(FRONT_BAND);
    g.rect(MARGIN_PX, MARGIN_PX, bed, w).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
  } else if (look.kind === 'box') {
    g.roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
      .fill(0xffffff)
      .rect(MARGIN_PX + HULL_PX * 0.8, MARGIN_PX + 2, HULL_PX * 0.13, w - 4)
      .fill(FRONT_BAND)
      .roundRect(MARGIN_PX, MARGIN_PX, HULL_PX, w, w * 0.18)
      .stroke({ width: 2.5, color: EDGE });
  } else {
    const [x0, x1] = [MARGIN_PX + 1, MARGIN_PX + HULL_PX - 1];
    const [top, bottom] = [MARGIN_PX + 1, MARGIN_PX + w - 1];
    const nose = 4;
    const body = [x0 + 2, top, x1 - nose, top, x1, top + nose, x1, bottom - nose, x1 - nose, bottom, x0 + 2, bottom, x0, bottom - 2, x0, top + 2];
    g.poly(body).fill(0xffffff);
    // The glacis plate, at the front.
    g.poly([x1 - nose - HULL_PX * 0.12, top + 2, x1 - nose, top + 2, x1 - 2, top + nose + 1, x1 - 2, bottom - nose - 1, x1 - nose, bottom - 2, x1 - nose - HULL_PX * 0.12, bottom - 2]).fill(FRONT_BAND);
    // The engine deck's grille, at the back.
    for (let i = 0; i < 4; i++) g.rect(x0 + 4 + i * 3, top + 4, 1.2, bottom - top - 8).fill(FRONT_BAND);
    g.poly(body).stroke({ width: 2.5, color: EDGE });
  }
  return { g, frame: new Rectangle(0, 0, HULL_PX + 2 * MARGIN_PX, w + 2 * MARGIN_PX) };
}

/** A turret with a black barrel `look.barrel` radii long along +x from its pivot, the pivot
 * `TURRET_PIVOT_PX` from the left and in the middle: a ring, a wedge with a commander's hatch
 * and a fume extractor partway along its gun, a shield plate bent forward around the gun
 * with a muzzle brake at its end, or a rack of launch tubes. */
export function turretArt(look: TurretLook): Art {
  const g = new Graphics();
  const r = TURRET_RING_PX;
  const c = MARGIN_PX + r;
  const barrel = look.barrel * r;
  if (look.shape === 'rack') {
    // A box of launch tubes from just behind the pivot to `barrel` radii ahead of it, the
    // tubes' black mouths in rows at its front.
    const [x0, x1, half] = [c - r, c + barrel, 0.9 * r];
    g.rect(x0, c - half, x1 - x0, 2 * half).fill(0xffffff).stroke({ width: 2, color: EDGE });
    for (let row = 0; row < 4; row++) {
      for (let col = 0; col < 2; col++) {
        g.circle(x1 - 0.22 * r - col * 0.4 * r, c - half + (row + 0.5) * (half / 2), 0.15 * r).fill(BARREL);
      }
    }
  } else if (look.shape === 'ring') {
    g.circle(c, c, r).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
    g.rect(c, c - 0.14 * r, barrel, 0.28 * r).fill(BARREL);
  } else if (look.shape === 'shield') {
    g.rect(c - 0.5 * r, c - 0.12 * r, barrel + 0.5 * r, 0.24 * r).fill(BARREL); // the gun
    g.rect(c + barrel - 0.35 * r, c - 0.2 * r, 0.35 * r, 0.4 * r).fill(BARREL); // its muzzle brake
    // The shield: a plate bent forward at the gun, its wings swept back.
    const [x, nose, thick, wing] = [c + 0.1 * r, 0.3 * r, 0.15 * r, 0.95 * r];
    g.poly([x - thick, c - wing, x + nose - thick, c, x - thick, c + wing, x + thick, c + wing, x + nose + thick, c, x + thick, c - wing])
      .fill(0xffffff)
      .stroke({ width: 2, color: EDGE });
  } else {
    const wedge = WEDGE.map((v) => c + v * r);
    g.poly(wedge).fill(0xffffff).stroke({ width: 2.5, color: EDGE });
    g.circle(c - 0.35 * r, c - 0.38 * r, 0.2 * r).stroke({ width: 1.5, color: EDGE });
    g.rect(c + 0.6 * r, c - 0.12 * r, barrel - 0.6 * r, 0.24 * r).fill(BARREL);
    g.rect(c + 0.6 * r + (barrel - 0.6 * r) * 0.5, c - 0.2 * r, 0.45 * r, 0.4 * r).fill(BARREL);
  }
  return { g, frame: new Rectangle(0, 0, c + barrel + MARGIN_PX, 2 * c) };
}

/** Where a turret texture's pivot is, from its left edge, px. */
export const TURRET_PIVOT_PX = MARGIN_PX + TURRET_RING_PX;

/** A plane (nose to +x, `size` px long) with its side's `mark` on the wings. */
export function planeArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 36 × 36 box, scaled to its size.
  g.scaleTransform(size / 36, size / 36);
  g.roundRect(2, 16.3, 33, 3.4, 1.7).fill(AIRCRAFT);
  g.poly([21, 16, 12, 2.5, 8.5, 2.5, 12, 16, 12, 20, 8.5, 33.5, 12, 33.5, 21, 20]).fill(AIRCRAFT);
  g.poly([7, 17, 3, 10.5, 1, 10.5, 2.5, 17, 2.5, 19, 1, 25.5, 3, 25.5, 7, 19]).fill(AIRCRAFT);
  g.circle(12.5, 7, 1.6).fill(mark).circle(12.5, 29, 1.6).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A drone (nose to +x, `size` px long) with its side's `mark` on the wings. */
export function droneArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 22 × 22 box, scaled to its size.
  g.scaleTransform(size / 22, size / 22);
  g.roundRect(3, 10, 17, 2, 1).fill(AIRCRAFT);
  g.roundRect(10.5, 1, 2.6, 20, 1).fill(AIRCRAFT);
  g.moveTo(4.5, 11).lineTo(1, 6.5).moveTo(4.5, 11).lineTo(1, 15.5).stroke({ width: 1.4, color: AIRCRAFT });
  g.circle(11.8, 4, 1).fill(mark).circle(11.8, 18, 1).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}
