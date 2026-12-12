// The units' placeholder art, drawn once into textures (plan M11.3): a vehicle's hull and
// turret, white with grey edges so its side's tint colors them as a dot is colored; and the
// aircraft's silhouettes (a bomber, an attack jet, a drone, a cruise missile), grey with
// their side's marks. The battlefield's ability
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
 * a Humvee: its wheels at the sides, the hood, windshield, roof and bed; or a cross
 * carriage: four legs to their pads, inside a ring of sandbags.
 * `HULL_PX` long, from `MARGIN_PX`. */
export function hullArt(look: HullLook): Art {
  const w = HULL_PX * look.width;
  const g = new Graphics();
  if (look.kind === 'launcher') {
    // The ring of sandbags; inside it the truck's cab at the front (+x), its hitch, and the
    // long trailer the canisters turn on, its four stabilizer legs out at the corners.
    const [cx, cy] = [MARGIN_PX + HULL_PX / 2, MARGIN_PX + w / 2];
    const ring = Math.min(HULL_PX, w) / 2 - 3;
    sandbagRing(g, cx, cy, ring, 16);
    const [half, length] = [ring * 0.28, ring * 1.25];
    const [back, front] = [cx - length * 0.62, cx + length * 0.38];
    for (const [x, y] of [[back + 3, -1], [back + 3, 1], [front - 6, -1], [front - 6, 1]] as const) {
      g.moveTo(x, cy + y * half).lineTo(x + y * 0 - 3, cy + y * (half + 7)).stroke({ width: 2.2, color: EDGE, cap: 'round' });
    }
    g.roundRect(back, cy - half, front - back, 2 * half, 2).fill(0xffffff).stroke({ width: 2, color: EDGE });
    g.moveTo(front, cy).lineTo(front + 4, cy).stroke({ width: 2.5, color: EDGE });
    const cab = ring * 0.34;
    g.roundRect(front + 4, cy - half * 1.05, cab, 2 * half * 1.05, 3).fill(0xffffff).stroke({ width: 2, color: EDGE });
    g.rect(front + 4 + cab * 0.62, cy - half * 0.8, cab * 0.18, half * 1.6).fill(FRONT_BAND);
  } else if (look.kind === 'cross') {
    // The ring of sandbags round the gun: a chain of rounded bags; inside it the carriage's
    // four legs, out along the diagonals to their round pads, and its round middle.
    const [cx, cy] = [MARGIN_PX + HULL_PX / 2, MARGIN_PX + w / 2];
    const ring = Math.min(HULL_PX, w) / 2 - 3;
    sandbagRing(g, cx, cy, ring, 14);
    const leg = ring * 0.62;
    for (const a of [Math.PI / 4, (3 * Math.PI) / 4, (5 * Math.PI) / 4, (7 * Math.PI) / 4]) {
      const [x, y] = [cx + Math.cos(a) * leg, cy + Math.sin(a) * leg];
      g.moveTo(cx, cy).lineTo(x, y).stroke({ width: 4, color: EDGE, cap: 'round' });
      g.moveTo(cx, cy).lineTo(x, y).stroke({ width: 2.2, color: 0xffffff, cap: 'round' });
      g.circle(x, y, 2.6).fill(0xffffff).stroke({ width: 1.2, color: EDGE });
    }
    g.circle(cx, cy, ring * 0.32).fill(0xffffff).stroke({ width: 2, color: EDGE });
  } else if (look.kind === 'trail') {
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

/** A ring of `bags` rounded sandbags round (`cx`, `cy`), `ring` px out. */
function sandbagRing(g: Graphics, cx: number, cy: number, ring: number, bags: number): void {
  for (let i = 0; i < bags; i++) {
    const a = (i / bags) * Math.PI * 2;
    g.ellipse(cx + Math.cos(a) * ring, cy + Math.sin(a) * ring, 4.2, 3.2).fill(FRONT_BAND).stroke({ width: 1, color: EDGE });
  }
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
  if (look.shape === 'canisters') {
    // A turntable, and on it four big canisters side by side from just behind it to
    // `barrel` radii ahead, raised: their lids at the front show as dark ovals, a band
    // round each near the back.
    g.circle(c, c, 0.8 * r).fill(FRONT_BAND).stroke({ width: 1.5, color: EDGE });
    const [x0, x1] = [c - 0.7 * r, c + barrel];
    const tube = 0.5 * r;
    for (let i = 0; i < 4; i++) {
      const y = c - 2 * tube + i * tube;
      g.roundRect(x0, y + 0.04 * r, x1 - x0, tube - 0.08 * r, 0.12 * r).fill(0xffffff).stroke({ width: 1.5, color: EDGE });
      g.rect(x0 + 0.3 * r, y + 0.04 * r, 0.12 * r, tube - 0.08 * r).fill(FRONT_BAND);
      g.ellipse(x1 - 0.14 * r, y + tube / 2, 0.12 * r, tube * 0.36).fill(BARREL);
    }
  } else if (look.shape === 'twin') {
    // A boxy turret, a long thin barrel along each side, and a radar dish at its back.
    const [x0, x1, half] = [c - 0.9 * r, c + 0.8 * r, 0.75 * r];
    for (const y of [c - 0.95 * r, c + 0.75 * r]) g.rect(c, y, barrel, 0.2 * r).fill(BARREL);
    g.roundRect(x0, c - half, x1 - x0, 2 * half, 0.2 * r).fill(0xffffff).stroke({ width: 2, color: EDGE });
    g.rect(c + 0.15 * r, c - 0.25 * r, 0.45 * r, 0.5 * r).fill(FRONT_BAND);
    g.ellipse(c - 0.6 * r, c, 0.22 * r, 0.6 * r).fill(FRONT_BAND).stroke({ width: 1.5, color: EDGE });
  } else if (look.shape === 'missiles') {
    // Two boxes of four tubes, either side of a turret with a radar on top, their black
    // mouths to the front.
    const [x0, x1] = [c - 0.6 * r, c + barrel * 0.6];
    for (const y of [c - 1.0 * r, c + 0.35 * r]) {
      g.rect(x0, y, x1 - x0, 0.65 * r).fill(0xffffff).stroke({ width: 1.5, color: EDGE });
      for (let row = 0; row < 2; row++) {
        for (let col = 0; col < 2; col++) g.circle(x1 - 0.18 * r - col * 0.3 * r, y + 0.16 * r + row * 0.33 * r, 0.11 * r).fill(BARREL);
      }
    }
    g.circle(c, c, 0.42 * r).fill(0xffffff).stroke({ width: 2, color: EDGE });
    g.rect(c - 0.12 * r, c - 0.32 * r, 0.24 * r, 0.64 * r).fill(FRONT_BAND).stroke({ width: 1, color: EDGE });
  } else if (look.shape === 'rack') {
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

/** A bomber after an F-15 (nose to +x, `size` px long), with its side's `mark` on the
 * wings: a long, wide body, big swept wings with clipped tips, two tail fins at the back
 * and the tailplanes behind them. A generic shape, without markings. */
export function bomberArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 39.
  g.scaleTransform(size / 40, size / 40);
  g.poly([39, 20, 33, 18.2, 8, 17.4, 3, 18, 3, 22, 8, 22.6, 33, 21.8]).fill(AIRCRAFT); // body
  g.poly([25, 17.6, 15, 5, 11, 5, 9.5, 17.6]).fill(AIRCRAFT); // wings
  g.poly([25, 22.4, 15, 35, 11, 35, 9.5, 22.4]).fill(AIRCRAFT);
  g.poly([8, 17.6, 3, 11, 1, 11, 2.5, 17.6]).fill(AIRCRAFT); // tailplanes
  g.poly([8, 22.4, 3, 29, 1, 29, 2.5, 22.4]).fill(AIRCRAFT);
  g.rect(3, 16.2, 6, 1.4).fill(AIRCRAFT).rect(3, 22.4, 6, 1.4).fill(AIRCRAFT); // the two fins
  g.circle(14, 10, 1.7).fill(mark).circle(14, 30, 1.7).fill(mark);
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

/** An attack jet after an Su-25 (nose to +x, `size` px long), with its side's `mark` on the
 * wings: a long, narrow body, long wings swept only a little, an engine pod along each side
 * of the body at the wing roots, pylons under the wings, one tail fin and the tailplanes. A
 * generic shape, without markings. */
export function attackJetArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 39.
  g.scaleTransform(size / 40, size / 40);
  g.poly([39, 20, 34, 18.6, 6, 18.6, 3, 19.3, 3, 20.7, 6, 21.4, 34, 21.4]).fill(AIRCRAFT); // body
  g.poly([24, 18.8, 19, 2.5, 15.5, 2.5, 16.5, 18.8]).fill(AIRCRAFT); // wings
  g.poly([24, 21.2, 19, 37.5, 15.5, 37.5, 16.5, 21.2]).fill(AIRCRAFT);
  g.roundRect(9, 15.6, 15, 3.2, 1.4).fill(AIRCRAFT).roundRect(9, 21.2, 15, 3.2, 1.4).fill(AIRCRAFT); // engines
  g.poly([8, 18.8, 4, 12, 2, 12, 3, 18.8]).fill(AIRCRAFT); // tailplanes
  g.poly([8, 21.2, 4, 28, 2, 28, 3, 21.2]).fill(AIRCRAFT);
  for (const y of [7, 11, 29, 33]) g.rect(17, y - 0.5, 4, 1).fill(EDGE); // pylons
  g.circle(17.5, 5, 1.6).fill(mark).circle(17.5, 35, 1.6).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** An AWACS (nose to +x, `size` px long), with its side's `mark` on the wings: a long body,
 * long straight wings with four engines under them, a plain tail, and the rotodome, a wide
 * disc on struts over the rear of the body. A generic shape, without markings (plan M21). */
export function awacsArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 39.
  g.scaleTransform(size / 40, size / 40);
  g.roundRect(2, 18.3, 37, 3.4, 1.7).fill(AIRCRAFT); // body
  g.poly([24, 18.4, 18, 1.5, 15, 1.5, 17, 18.4]).fill(AIRCRAFT); // wings
  g.poly([24, 21.6, 18, 38.5, 15, 38.5, 17, 21.6]).fill(AIRCRAFT);
  for (const y of [6.5, 12, 28, 33.5]) g.roundRect(18.5, y - 0.9, 4.5, 1.8, 0.9).fill(AIRCRAFT); // engines
  g.poly([6, 18.4, 3, 11, 1, 11, 2, 18.4]).fill(AIRCRAFT); // tailplanes
  g.poly([6, 21.6, 3, 29, 1, 29, 2, 21.6]).fill(AIRCRAFT);
  g.circle(10.5, 20, 6).fill(AIRCRAFT).stroke({ width: 0.8, color: EDGE }); // the rotodome
  g.rect(7, 19.4, 7, 1.2).fill(EDGE);
  g.circle(16, 5, 1.5).fill(mark).circle(16, 35, 1.5).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A fighter after an F-16 (nose to +x, `size` px long), with its side's `mark` on the
 * wings: a slim body with a pointed nose, a cropped delta wing, one tail fin and the
 * tailplanes. A generic shape, without markings (plan M21). */
export function fighterArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 39.
  g.scaleTransform(size / 40, size / 40);
  g.poly([39, 20, 33, 18.7, 6, 18.4, 3, 19, 3, 21, 6, 21.6, 33, 21.3]).fill(AIRCRAFT); // body
  g.poly([25, 18.6, 14, 6, 11.5, 6, 11, 18.6]).fill(AIRCRAFT); // the cropped delta
  g.poly([25, 21.4, 14, 34, 11.5, 34, 11, 21.4]).fill(AIRCRAFT);
  g.poly([7, 18.6, 3.5, 12.5, 1.5, 12.5, 2.5, 18.6]).fill(AIRCRAFT); // tailplanes
  g.poly([7, 21.4, 3.5, 27.5, 1.5, 27.5, 2.5, 21.4]).fill(AIRCRAFT);
  g.rect(3, 19.4, 7, 1.2).fill(EDGE); // the fin, seen from above
  g.circle(14, 9, 1.4).fill(mark).circle(14, 31, 1.4).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A loitering munition (nose to +x, `size` px long), with its side's `mark` on its body: a
 * small round body, an X of four narrow wings at its middle and a smaller X at the tail
 * (plan M21). */
export function loiterArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 22 × 22 box, scaled to its size; nose at x 21.
  g.scaleTransform(size / 22, size / 22);
  const wing = (x: number, reach: number, width: number) => {
    for (const s of [-1, 1]) {
      g.poly([x + width, 11, x + 1.5, 11 + s * reach, x - 0.5, 11 + s * reach, x - width, 11]).fill(AIRCRAFT);
    }
  };
  wing(12, 9, 1.4);
  wing(4, 5, 1);
  g.roundRect(1.5, 9.8, 19.5, 2.4, 1.2).fill(AIRCRAFT); // body
  g.rect(15, 9.8, 1.2, 2.4).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A cruise missile (nose to +x, `size` px long), with its side's `mark` on its body: a thin
 * body with a rounded nose, small straight wings at its middle and a cross of fins at the
 * back. */
export function missileArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 24 × 24 box, scaled to its size; nose at x 23.
  g.scaleTransform(size / 24, size / 24);
  g.roundRect(2, 11, 21, 2, 1).fill(AIRCRAFT); // body
  g.poly([14, 11, 11.5, 5.5, 10, 5.5, 11, 11]).fill(AIRCRAFT); // wings
  g.poly([14, 13, 11.5, 18.5, 10, 18.5, 11, 13]).fill(AIRCRAFT);
  g.poly([4.5, 11, 2.5, 8.5, 1.5, 8.5, 2, 11]).fill(AIRCRAFT); // fins
  g.poly([4.5, 13, 2.5, 15.5, 1.5, 15.5, 2, 13]).fill(AIRCRAFT);
  g.rect(17, 11, 1.4, 2).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}
