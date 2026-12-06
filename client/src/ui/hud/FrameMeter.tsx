import { type FrameView, useViewModel } from '../../state/store';

/** How smooth the frames are: 50 fps and up, 30 and up, below. */
export type FrameLevel = 'good' | 'fair' | 'poor';

export function frameLevel(fps: number): FrameLevel {
  if (fps >= 50) return 'good';
  if (fps >= 30) return 'fair';
  return 'poor';
}

const ms = (n: number) => n.toFixed(1);

/** The meter's lines. `rest`: what the frame took beyond drawing and rendering (the GPU, the
 * browser, the UI, waiting for the screen). `stepMs`: one sim tick in the worker, once
 * running. */
export function frameMeterLines(frame: FrameView, stepMs: number | undefined): string[] {
  const rest = Math.max(0, frame.frameMs - frame.drawMs - frame.renderMs);
  const lines = [
    `${Math.round(frame.fps)} fps · ${ms(frame.frameMs)} ms · worst ${ms(frame.worstMs)}`,
    `draw ${ms(frame.drawMs)} · render ${ms(frame.renderMs)} · rest ${ms(rest)}`,
  ];
  if (frame.slowest) lines.push(`slowest ${frame.slowest.layer} ${ms(frame.slowest.ms)}`);
  if (stepMs !== undefined) lines.push(`sim ${frame.ticksPerSecond.toFixed(1)} t/s · step ${ms(stepMs)}`);
  return lines;
}

/** Frame rate and what the frames cost, for finding where a slow battle loses its time
 * (F2, or Settings). */
export function FrameMeter() {
  const frame = useViewModel((vm) => vm.frame);
  const stepMs = useViewModel((vm) => (vm.sim.kind === 'running' ? vm.sim.stepMs : undefined));
  const [head, ...rest] = frameMeterLines(frame, stepMs);
  return (
    <div className="frame-meter tabular" data-testid="frame-meter" data-level={frameLevel(frame.fps)} aria-label="Frame meter">
      <div className="frame-meter-head">{head}</div>
      {rest.map((line) => (
        <div key={line.split(' ')[0]}>{line}</div>
      ))}
    </div>
  );
}
