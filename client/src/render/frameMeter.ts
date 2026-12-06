/** What the battlefield's frames cost over the last sample, for the frame meter. All in ms
 * except `fps`. `draw`: our layers' updates (JS); `render`: Pixi turning the scene into GPU
 * commands (CPU side). What the frame took beyond those two is the browser, the GPU, the
 * UI or the worker's messages. */
export type FrameStats = {
  fps: number;
  /** The mean time between frames. */
  frameMs: number;
  /** The longest time between two frames. */
  worstMs: number;
  drawMs: number;
  renderMs: number;
  /** The layer that took longest to update, on average. */
  slowest: { layer: string; ms: number } | undefined;
};

export const NO_FRAMES: FrameStats = { fps: 0, frameMs: 0, worstMs: 0, drawMs: 0, renderMs: 0, slowest: undefined };

/** Adds up frame times until `take` reports and starts over. */
export class FrameMeter {
  private frames = 0;
  private totalMs = 0;
  private worstMs = 0;
  private drawMs = 0;
  private renderMs = 0;
  private readonly layerMs = new Map<string, number>();

  /** One frame: the time since the last (`deltaMs`), and what drawing and rendering it took. */
  frame(deltaMs: number, drawMs: number, renderMs: number): void {
    this.frames += 1;
    this.totalMs += deltaMs;
    this.worstMs = Math.max(this.worstMs, deltaMs);
    this.drawMs += drawMs;
    this.renderMs += renderMs;
  }

  /** What one layer's update took this frame. */
  layer(name: string, ms: number): void {
    this.layerMs.set(name, (this.layerMs.get(name) ?? 0) + ms);
  }

  /** The means and the worst since the last `take`. */
  take(): FrameStats {
    const n = this.frames;
    let slowest: FrameStats['slowest'];
    for (const [layer, ms] of this.layerMs) {
      if (!slowest || ms > slowest.ms) slowest = { layer, ms };
    }
    const stats: FrameStats =
      n === 0
        ? NO_FRAMES
        : {
            fps: this.totalMs > 0 ? (1000 * n) / this.totalMs : 0,
            frameMs: this.totalMs / n,
            worstMs: this.worstMs,
            drawMs: this.drawMs / n,
            renderMs: this.renderMs / n,
            slowest: slowest && { layer: slowest.layer, ms: slowest.ms / n },
          };
    this.frames = 0;
    this.totalMs = 0;
    this.worstMs = 0;
    this.drawMs = 0;
    this.renderMs = 0;
    this.layerMs.clear();
    return stats;
  }
}
