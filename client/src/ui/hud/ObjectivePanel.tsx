import { useViewModel } from '../../state/store';
import { Panel } from '../kit/Panel';

const STATE_TEXT = { wired: 'wired', down: 'down' } as const;

export type ObjectivePanelProps = {
  /** Centers the camera on a point (m). Wired in app/. */
  onLook: (point: { x: number; y: number }) => void;
};

/** In the assault, top left: the mission and its objective; each bridge with work on it and
 * its wiring. A click on a bridge's row shows it, where its Blow button is once it's wired.
 * The clock is in the top bar. */
export function ObjectivePanel({ onLook }: ObjectivePanelProps) {
  const objective = useViewModel((vm) => vm.objective);
  const name = useViewModel((vm) => vm.briefing?.name);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (!objective || phase !== 'assault') return null;
  return (
    <Panel label="Objective" className="objective-panel" data-testid="objective-panel" data-tutorial="objective">
      {name && <span className="panel-title">{name}</span>}
      <span className="muted objective-line">{objective.text}</span>
      {objective.charges.map((c) => (
        <button
          type="button"
          key={c.bridge}
          className={`charge ${c.state}`}
          data-testid="charge"
          data-state={c.state}
          title={`Show ${c.name}`}
          onClick={() => onLook(c.at)}
        >
          <span>{c.name}</span>
          <span className="charge-state tabular">{c.state === 'wiring' ? `wiring ${Math.round(c.progress * 100)}%` : STATE_TEXT[c.state]}</span>
        </button>
      ))}
    </Panel>
  );
}
