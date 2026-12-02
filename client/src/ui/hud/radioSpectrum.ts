/** The radio's tuning strip as a spectrum: grey static across the band, and a burst at a
 * net's frequency for a few seconds after a line comes in on it. Pure, so it can be tested;
 * the handset draws a frame of it a dozen times a second. */

/** The strip's bars, and the bars the own net (Alpha, blue) and the hostile net (red) sit on. */
export const BARS = 80;
export const NET_BAR = { own: 20, hostile: 56 } as const;

export type Net = keyof typeof NET_BAR;

/** A line heard on a net, at `start` (ms, the clock the frames are drawn with). */
export type Burst = { net: Net; start: number };

/** A burst rises over `ATTACK_MS`, carries until `HOLD_MS` and is gone at `BURST_MS`. */
const ATTACK_MS = 120;
const HOLD_MS = 1600;
export const BURST_MS = 3200;
/** How wide a burst is, in bars (the Gaussian's sigma), and how tall at full strength. */
const WIDTH = 2.4;
const PEAK = 0.9;
/** The static's floor and how far it flickers above it. */
const STATIC_FLOOR = 0.04;
const STATIC_RANGE = 0.14;

export type Bar = { level: number; net: Net | 'none' };

/** How strong a burst is (0–1) `age` ms after it came in. */
export function envelope(age: number): number {
  if (age < 0 || age >= BURST_MS) return 0;
  if (age < ATTACK_MS) return age / ATTACK_MS;
  if (age < HOLD_MS) return 1;
  return 1 - (age - HOLD_MS) / (BURST_MS - HOLD_MS);
}

/** The bursts still on the air at `now`. */
export function live(bursts: readonly Burst[], now: number): Burst[] {
  return bursts.filter((b) => now - b.start < BURST_MS);
}

/** One frame of the strip at `now`: static on every bar, and each live burst's peak where it
 * rises above the static, colored by its net. `random` is `Math.random` outside tests. */
export function spectrum(bursts: readonly Burst[], now: number, random: () => number): Bar[] {
  // A voice isn't a steady tone: each burst's strength wavers frame to frame.
  const strength = bursts.map((b) => envelope(now - b.start) * (0.65 + 0.35 * random()));
  return Array.from({ length: BARS }, (_, i) => {
    let bar: Bar = { level: STATIC_FLOOR + STATIC_RANGE * random(), net: 'none' };
    bursts.forEach((b, k) => {
      const d = i - NET_BAR[b.net];
      const level = (strength[k] ?? 0) * PEAK * Math.exp(-(d * d) / (2 * WIDTH * WIDTH)) * (0.8 + 0.2 * random());
      if (level > bar.level) bar = { level, net: b.net };
    });
    return bar;
  });
}
