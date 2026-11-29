import { SPEEDS, type Speed } from '../bridge/protocol';
import { useViewModel } from '../state/store';

export function SpeedControl({ onSpeed }: { onSpeed: (speed: Speed) => void }) {
  const current = useViewModel((vm) => (vm.sim.kind === 'running' ? vm.sim.speed : null));

  return (
    <div className="speed-control" role="group" aria-label="Speed">
      {SPEEDS.map((speed) => (
        <button
          key={speed}
          type="button"
          aria-pressed={speed === current}
          disabled={current === null}
          onClick={() => onSpeed(speed)}
        >
          {speed}x
        </button>
      ))}
    </div>
  );
}
