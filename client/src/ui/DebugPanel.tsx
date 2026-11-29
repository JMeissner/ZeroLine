import type { View } from '../bridge/protocol';
import type { SquadStatus } from '../bridge/snapshot';
import { type ToolChoice, useViewModel } from '../state/store';

const STATUS_TEXT: Record<SquadStatus, string> = {
  holding: 'holding',
  moving: 'moving',
  arrived: 'arrived',
  noRoute: 'no route',
  unknown: 'unknown',
};

const TOOLS: { kind: ToolChoice; label: string }[] = [
  { kind: 'move', label: 'Move' },
  { kind: 'demolish', label: 'Blow up' },
];

const VIEWS: { view: View; label: string }[] = [
  { view: { kind: 'side', side: 'defender' }, label: 'Defender' },
  { view: { kind: 'side', side: 'attacker' }, label: 'Attacker' },
  { view: { kind: 'all' }, label: 'All' },
];

export type DebugPanelProps = {
  /** Picks a tool, or puts it away when it's already active. Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  /** Shows the battlefield as a side sees it, or everything. Wired in app/. */
  onView: (view: View) => void;
};

function sameView(a: View, b: View): boolean {
  return a.kind === 'all' ? b.kind === 'all' : b.kind === 'side' && a.side === b.side;
}

const count = (n: number) => n.toLocaleString('en-US');

/** Debug tools and readouts for M3–M4. The real HUD comes with prep (M6). */
export function DebugPanel({ onTool, onView }: DebugPanelProps) {
  const running = useViewModel((vm) => vm.sim.kind === 'running');
  const tool = useViewModel((vm) => vm.tool);
  const view = useViewModel((vm) => vm.view);
  const selection = useViewModel((vm) => vm.selection);
  const squads = useViewModel((vm) => vm.squads);
  const battle = useViewModel((vm) => vm.battle);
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
      <div className="tools" role="group" aria-label="View">
        {VIEWS.map(({ view: v, label }) => (
          <button key={label} type="button" aria-pressed={sameView(view, v)} disabled={!running} onClick={() => onView(v)}>
            {label}
          </button>
        ))}
      </div>
      {tool.kind === 'move' && (
        <div data-testid="selection">
          {selection
            ? [
                selection.unit,
                selection.side,
                STATUS_TEXT[selection.status],
                `${selection.alive}/${selection.size}`,
                `suppression ${selection.suppression.toFixed(1)}`,
              ].join(' · ')
            : 'click a squad'}
        </div>
      )}
      <div data-testid="squad-counts" data-moving={squads.moving}>
        {`squads: ${squads.total} · moving ${squads.moving} · arrived ${squads.arrived} · no route ${squads.noRoute}`}
      </div>
      <div
        data-testid="battle"
        data-seen={battle.seen[0] + battle.seen[1]}
        data-killed-defenders={battle.killed[0]}
        data-killed-attackers={battle.killed[1]}
      >
        <div>{`defenders: ${count(battle.seen[0])} seen · ${count(battle.killed[0])} killed`}</div>
        <div>{`attackers: ${count(battle.seen[1])} seen · ${count(battle.killed[1])} killed`}</div>
        <div>{`shots/s ${count(battle.shotsPerSecond)}`}</div>
      </div>
      <ol className="events" data-testid="events">
        {events.map((line, i) => (
          <li key={`${i}:${line}`}>{line}</li>
        ))}
      </ol>
    </div>
  );
}
