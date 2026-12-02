// Each battle's seed. The enemy commander picks among targets that score within its
// doctrine's `tie` with the rng, so with one seed for every battle it would open on the
// same axis every time. `?seed=<n>` pins every battle to n: the e2e tests and the backdrop
// capture, and a playtest to reproduce (the seed is logged, and `harness battle --seeds
// n..n` plays it natively).

/** Seeds fit in 32 bits, so they're short to read from the console and type back. */
const MAX = 0xffff_ffffn;

/** The pinned seed in `?seed=<n>`, if it's a whole number that fits. */
export function pinnedSeed(param: string | null): bigint | undefined {
  if (param === null || !/^\d{1,10}$/.test(param)) return undefined;
  const seed = BigInt(param);
  return seed <= MAX ? seed : undefined;
}

/** A fresh 32-bit seed. */
export function randomSeed(): bigint {
  return BigInt(crypto.getRandomValues(new Uint32Array(1))[0] ?? 0);
}

/** The seed for each new battle: `pinned` every time if given, otherwise `random()`. */
export function seeds(pinned: bigint | undefined, random: () => bigint = randomSeed): () => bigint {
  return () => pinned ?? random();
}
