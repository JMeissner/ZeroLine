import type { SquadStatus } from '../bridge/snapshot';
import { type ToolChoice, useViewModel } from '../state/store';

const STATUS_TEXT: Record<SquadStatus, string> = {
  holding: 'holding',
  moving: 'moving',
  arrived: 'arrived',
  noRoute: 'no route',
};

const TOOLS: { kind: ToolChoice; label: string }[] = [
  { kind: 'move', label: 'Move' },
  { kind: 'demolish', label: 'Blow up' },
];

export type DebugPanelProps = {
  /** Picks a tool, or puts it away when it's already active. Wired in app/. */
  onTool: (tool: ToolChoice) => void;
};

/** Debug tools and readouts for M3. The real HUD comes with prep (M6). */
export function DebugPanel({ onTool }: DebugPanelProps) {
  const running = useViewModel((vm) => vm.sim.kind === 'running');
  const tool = useViewModel((vm) => vm.tool);
  const selection = useViewModel((vm) => vm.selection);
  const squads = useViewModel((vm) => vm.squads);
  const events = useViewModel((vm) => vm.events);

  return (
    <div className="debug-panel" data-testid="debug-panel">
      <div className="tools" role="group" aria-label="Tools">
        {TOOLS.map(({ kind, label }) => (
          <button key={kind} type="button" aria-pressed={tool.kind === kind} disabled={!running} onClick={() => onTool(kind)}>
            {label}
          </button>
        ))}
      </div>
      {tool.kind === 'move' && (
        <div data-testid="selection">
          {selection ? `${selection.unit} · ${selection.side} · ${STATUS_TEXT[selection.status]}` : 'click a squad'}
        </div>
      )}
      <div data-testid="squad-counts" data-moving={squads.moving}>
        {`squads: ${squads.total} · moving ${squads.moving} · arrived ${squads.arrived} · no route ${squads.noRoute}`}
      </div>
      <ol className="events" data-testid="events">
        {events.map((line, i) => (
          <li key={`${i}:${line}`}>{line}</li>
        ))}
      </ol>
    </div>
  );
}
