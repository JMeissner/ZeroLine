// The aircraft's placeholder art, drawn once into textures (plans M11.3d, M18 to M22): each
// look's silhouette from above, nose to +x, grey with its side's marks, generic shapes after
// real types. `FlightLayer` draws them (a helicopter's rotors over them: `rotors.ts`).
import { Graphics, Rectangle } from 'pixi.js';
import type { AircraftLook } from './aircraft';
import { AIRCRAFT, DRONE_PX, PLANE_PX } from './palette';
import { type Art, EDGE } from './unitArt';

/** How long each look is drawn, screen px. */
export const SIZE_PX: Record<AircraftLook, number> = {
  drone: DRONE_PX,
  missile: DRONE_PX * 0.8,
  attack: PLANE_PX,
  bomber: PLANE_PX * 1.15,
  awacs: PLANE_PX * 1.4,
  fighter: PLANE_PX * 0.9,
  loiter: DRONE_PX * 0.7,
  gunship: PLANE_PX * 0.95,
  transport: PLANE_PX * 1.1,
  cargo: PLANE_PX * 1.4,
};

/** An aircraft look's silhouette, with its side's `mark`. */
export function aircraftArt(look: AircraftLook, mark: number): Art {
  const size = SIZE_PX[look];
  switch (look) {
    case 'drone':
      return droneArt(size, mark);
    case 'missile':
      return missileArt(size, mark);
    case 'attack':
      return attackJetArt(size, mark);
    case 'bomber':
      return bomberArt(size, mark);
    case 'awacs':
      return awacsArt(size, mark);
    case 'fighter':
      return fighterArt(size, mark);
    case 'loiter':
      return loiterArt(size, mark);
    case 'gunship':
      return gunshipArt(size, mark);
    case 'transport':
      return transportHelicopterArt(size, mark);
    case 'cargo':
      return cargoPlaneArt(size, mark);
  }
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

/** A gunship (nose to +x, `size` px long), without its rotor (`rotors.ts`), with its side's
 * `mark` on its stub wings: a slim body with a narrow nose, the wings with a rocket pod and a
 * rail under each, a long tail boom, its fin and the tail rotor beside it. A generic shape,
 * without markings (plan M22). */
export function gunshipArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 37.
  g.scaleTransform(size / 40, size / 40);
  g.poly([37, 20, 35, 18.4, 30, 17.2, 20, 17, 15, 18.6, 15, 21.4, 20, 23, 30, 22.8, 35, 21.6]).fill(AIRCRAFT); // body
  g.poly([15, 18.9, 2, 19.4, 2, 20.6, 15, 21.1]).fill(AIRCRAFT); // boom
  g.rect(20.5, 11, 3.6, 18).fill(AIRCRAFT); // stub wings
  for (const y of [11.5, 28.5]) g.roundRect(19.5, y - 1.2, 6.5, 2.4, 1).fill(AIRCRAFT).stroke({ width: 0.6, color: EDGE }); // pods
  for (const y of [14.2, 25.8]) g.rect(20, y - 0.5, 5.5, 1).fill(EDGE); // rails
  g.poly([5, 19.4, 2.5, 16, 1, 16, 2, 19.4]).fill(AIRCRAFT); // tailplane
  g.rect(0.8, 20.8, 5, 0.9).fill(EDGE); // the tail rotor, edge on
  g.roundRect(30, 18.9, 4.5, 2.2, 1).fill(EDGE); // the cockpit
  g.circle(22.3, 16.2, 1.1).fill(mark).circle(22.3, 23.8, 1.1).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A transport helicopter with tandem rotors (nose to +x, `size` px long), without them
 * (`rotors.ts`), with its side's `mark` on its back: a long, fat body with a round nose, the
 * rear pylon over the open ramp, and the fuel bulges along its sides. A generic shape, without
 * markings (plan M22). */
export function transportHelicopterArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 37.
  g.scaleTransform(size / 40, size / 40);
  for (const y of [14.9, 25.1]) g.roundRect(11, y - 1.2, 16, 2.4, 1.2).fill(AIRCRAFT); // bulges
  g.roundRect(4, 15.6, 33, 8.8, 4).fill(AIRCRAFT).stroke({ width: 0.6, color: EDGE }); // body
  g.rect(4, 17.6, 3, 4.8).fill(EDGE); // the ramp
  g.roundRect(6, 18, 5.5, 4, 1.6).fill(AIRCRAFT).stroke({ width: 0.6, color: EDGE }); // rear pylon
  g.roundRect(29.5, 18.2, 4, 3.6, 1.4).fill(AIRCRAFT).stroke({ width: 0.6, color: EDGE }); // front pylon
  g.poly([35.8, 17.6, 37, 20, 35.8, 22.4, 34.6, 22.4, 34.6, 17.6]).fill(EDGE); // the cockpit
  g.circle(20, 20, 1.6).fill(mark);
  return { g, frame: new Rectangle(0, 0, size, size) };
}

/** A transport plane (nose to +x, `size` px long), with its side's `mark` on the wings: a
 * fat body, long straight wings with four propeller engines ahead of them, and a wide tail.
 * A generic shape, without markings (plan M22). */
export function cargoPlaneArt(size: number, mark: number): Art {
  const g = new Graphics();
  // Drawn in a 40 × 40 box, scaled to its size; nose at x 38.
  g.scaleTransform(size / 40, size / 40);
  g.poly([38, 20, 36, 17.9, 14, 17.4, 2, 19, 2, 21, 14, 22.6, 36, 22.1]).fill(AIRCRAFT); // body
  g.poly([25.5, 17.8, 24.5, 1.5, 21, 1.5, 19.5, 17.8]).fill(AIRCRAFT); // wings
  g.poly([25.5, 22.2, 24.5, 38.5, 21, 38.5, 19.5, 22.2]).fill(AIRCRAFT);
  for (const y of [6, 12, 28, 34]) {
    g.roundRect(22.5, y - 0.9, 6, 1.8, 0.9).fill(AIRCRAFT); // engines
    g.rect(28.6, y - 2.3, 0.7, 4.6).fill({ color: EDGE, alpha: 0.7 }); // propellers
  }
  g.poly([7, 18.6, 5.5, 11, 2.5, 11, 2, 18.8]).fill(AIRCRAFT); // tailplanes
  g.poly([7, 21.4, 5.5, 29, 2.5, 29, 2, 21.2]).fill(AIRCRAFT);
  g.rect(2, 19.5, 7, 1).fill(EDGE); // the fin, from above
  g.circle(22.7, 4.2, 1.4).fill(mark).circle(22.7, 35.8, 1.4).fill(mark);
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
