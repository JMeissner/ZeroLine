import { type SimView, useViewModel } from '../state/store';

export function SimStatusBadge() {
  const sim = useViewModel((vm) => vm.sim);

  return (
    <div className="sim-status" data-testid="sim-status" data-state={sim.kind}>
      {label(sim)}
    </div>
  );
}

function label(sim: SimView): string {
  switch (sim.kind) {
    case 'loading':
      return 'sim.wasm · loading…';
    case 'ready':
      return `sim.wasm · tick ${sim.status.tick} · 0x${sim.status.stateHash}`;
    case 'failed':
      return `sim.wasm · failed: ${sim.message}`;
  }
}
