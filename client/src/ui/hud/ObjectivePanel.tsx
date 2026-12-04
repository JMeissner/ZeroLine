import { useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { Panel } from '../kit/Panel';

const STATE_TEXT = { wired: 'wired', down: 'down' } as const;

export type ObjectivePanelProps = {
  /** Blows a wired bridge. Wired in app/. */
  onBlow: (bridge: number) => void;
};

/** In the assault, top left: the mission and its objective; each bridge with work on it,
 * its wiring, and Blow once it's wired. The clock is in the top bar. */
export function ObjectivePanel({ onBlow }: ObjectivePanelProps) {
  const objective = useViewModel((vm) => vm.objective);
  const name = useViewModel((vm) => vm.briefing?.name);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (!objective || phase !== 'assault') return null;
  return (
    <Panel label="Objective" className="objective-panel" data-testid="objective-panel" data-tutorial="objective">
      {name && <span className="panel-title">{name}</span>}
      <span className="muted objective-line">{objective.text}</span>
      {objective.charges.map((c) => (
        <div key={c.bridge} className={`charge ${c.state}`} data-testid="charge" data-state={c.state}>
          <span>{c.name}</span>
          <span className="charge-state tabular">{c.state === 'wiring' ? `wiring ${Math.round(c.progress * 100)}%` : STATE_TEXT[c.state]}</span>
          {c.state === 'wired' && (
            <Button variant="primary" className="small" onClick={() => onBlow(c.bridge)}>
              Blow
            </Button>
          )}
        </div>
      ))}
    </Panel>
  );
}
