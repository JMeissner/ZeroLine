import { type SimView, useViewModel } from '../state/store';

/** Debug readout: the sim's state, tick, agents, frame rate, step time and zoom. Shown with
 * the debug panel; always in the page, for the e2e tests. */
export function SimStatusBadge() {
  const sim = useViewModel((vm) => vm.sim);
  const fps = useViewModel((vm) => vm.frame.fps);
  const zoom = useViewModel((vm) => vm.zoom);

  return (
    <div
      className="sim-status"
      data-testid="sim-status"
      data-state={sim.kind}
      data-tick={sim.kind === 'running' ? sim.tick : undefined}
      data-clock={sim.kind === 'running' ? sim.clock.kind : undefined}
      data-zoom={zoom.toFixed(2)}
    >
      {label(sim, fps, zoom)}
    </div>
  );
}

function label(sim: SimView, fps: number, zoom: number): string {
  switch (sim.kind) {
    case 'loading':
      return 'sim.wasm · loading…';
    case 'running':
      return [
        sim.mapName,
        `tick ${sim.tick}${sim.clock.kind === 'paused' ? ' (paused)' : ''}`,
        `${sim.agentCount} agents`,
        `${Math.round(fps)} fps`,
        `step ${sim.stepMs.toFixed(2)} ms`,
        `zoom ${zoom.toFixed(1)}x`,
      ].join(' · ');
    case 'failed':
      return `sim.wasm · failed: ${sim.message}`;
  }
}
