/** A rectangle in meters. */
export interface Patch {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Which of the rubble colors a piece of debris takes. */
export type Shade = 'stone' | 'dark' | 'brick';

/** A piece of debris: a jagged polygon (x, y pairs, m) inside its patch. */
export interface Chunk {
  points: number[];
  shade: Shade;
}

/** About one chunk per this many square meters. */
const AREA_PER_CHUNK = 1.6;
/** A chunk's radius, m. */
const SMALLEST = 0.25;
const LARGEST = 0.9;
const SHADES: Shade[] = ['stone', 'stone', 'dark', 'brick'];

/**
 * The debris scattered over a destroyed building's patch: jagged triangles and quads of
 * stone, shadow and brick. Drawn from `seed` (the building's index), so a building's rubble
 * looks the same every time it's drawn; every point stays inside the patch.
 */
export function rubbleChunks(patch: Patch, seed: number): Chunk[] {
  const random = mulberry32(seed * 0x9e3779b1 + 1);
  const count = Math.max(4, Math.round((patch.width * patch.height) / AREA_PER_CHUNK));
  const chunks: Chunk[] = [];
  for (let i = 0; i < count; i++) {
    const cx = patch.x + random() * patch.width;
    const cy = patch.y + random() * patch.height;
    const r = SMALLEST + random() * (LARGEST - SMALLEST);
    const corners = random() < 0.5 ? 3 : 4;
    const turn = random() * Math.PI * 2;
    const points: number[] = [];
    for (let c = 0; c < corners; c++) {
      const angle = turn + (c / corners) * Math.PI * 2 + (random() - 0.5) * 0.8;
      const reach = r * (0.6 + random() * 0.4);
      points.push(
        clamp(cx + Math.cos(angle) * reach, patch.x, patch.x + patch.width),
        clamp(cy + Math.sin(angle) * reach, patch.y, patch.y + patch.height),
      );
    }
    chunks.push({ points, shade: SHADES[Math.floor(random() * SHADES.length)] ?? 'stone' });
  }
  return chunks;
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** A small seeded PRNG: numbers in [0, 1). */
function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
