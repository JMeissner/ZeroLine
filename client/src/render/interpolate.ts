// Smooth motion from 20 Hz snapshots: draw each agent between its previous and
// current position. The picture runs one tick behind the sim, which is invisible.
import type { Snapshot } from '../bridge/snapshot';

/** How far between the snapshot's previous and current positions to draw, in [0, 1]. */
export function alphaAt(nowMs: number, receivedAtMs: number, tickMs: number): number {
  if (tickMs <= 0) return 1;
  return Math.min(1, Math.max(0, (nowMs - receivedAtMs) / tickMs));
}

/** Writes interpolated positions as x, y pairs into `out` (length ≥ 2 × agentCount). */
export function interpolate(snapshot: Snapshot, alpha: number, out: Float32Array): void {
  const { floats, agentCount } = snapshot;
  const { stride, prevX, prevY, x, y } = snapshot.fields;
  for (let i = 0; i < agentCount; i++) {
    const at = i * stride;
    const px = floats[at + prevX] ?? 0;
    const py = floats[at + prevY] ?? 0;
    out[2 * i] = px + ((floats[at + x] ?? 0) - px) * alpha;
    out[2 * i + 1] = py + ((floats[at + y] ?? 0) - py) * alpha;
  }
}
