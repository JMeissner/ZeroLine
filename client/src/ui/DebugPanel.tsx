import { useState } from 'react';
import type { View } from '../bridge/protocol';
import type { SquadStatus } from '../bridge/snapshot';
import { type SquadCounts, type SquadSelection, type ToolChoice, useViewModel } from '../state/store';

const STATUS_TEXT: Record<SquadStatus, string> = {
  holding: 'holding',
  moving: 'moving',
  arrived: 'arrived',
  noRoute: 'no route',
  inContact: 'in contact',
  assaulting: 'assaulting',
  fallingBack: 'falling back',
  routed: 'routed',
  garrisoned: 'garrisoned',
  pinned: 'pinned',
  unknown: 'unknown',
};

/** One line of the selection: `Rifle squad · defender · in contact · 7/10 · morale 0.62 ·
 * suppression 0.40`. An enemy squad's morale isn't known, so it's left out. */
export function selectionText(s: SquadSelection): string {
  const parts = [s.unit, s.side, STATUS_TEXT[s.status], `${s.alive}/${s.size}`];
  if (s.own) parts.push(`morale ${s.morale.toFixed(2)}`);
  parts.push(`suppression ${s.suppression.toFixed(2)}`);
  return parts.join(' · ');
}

/** The squad counts line, by status. */
export function countsText(c: SquadCounts): string {
  return [
    `squads: ${c.total}`,
    `moving ${c.moving}`,
    `arrived ${c.arrived}`,
    `in contact ${c.inContact}`,
    `pinned ${c.pinned}`,
    `falling back ${c.fallingBack}`,
    `routed ${c.routed}`,
    `garrisoned ${c.garrisoned}`,
    `no route ${c.noRoute}`,
  ].join(' · ');
}

const TOOLS: { kind: 'move' | 'demolish'; label: string }[] = [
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

/** Debug tools and readouts, collapsed behind a toggle so the prep panel has room. */
export function DebugPanel({ onTool, onView }: DebugPanelProps) {
  const [open, setOpen] = useState(false);
  return (
    <div className="debug-panel" data-testid="debug-panel">
      <button type="button" className="toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
        Debug
      </button>
      {open && <DebugReadouts onTool={onTool} onView={onView} />}
    </div>
  );
}

function DebugReadouts({ onTool, onView }: DebugPanelProps) {
  const running = useViewModel((vm) => vm.sim.kind === 'running');
  const tool = useViewModel((vm) => vm.tool);
  const view = useViewModel((vm) => vm.view);
  const selection = useViewModel((vm) => vm.selection);
  const squads = useViewModel((vm) => vm.squads);
  const battle = useViewModel((vm) => vm.battle);
  const events = useViewModel((vm) => vm.events);

  return (
    <>
      <div className="tools" role="group" aria-label="Tools">
        {TOOLS.map(({ kind, label }) => (
          <button key={kind} type="button" aria-pressed={tool.kind === kind} disabled={!running} onClick={() => onTool({ kind })}>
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
          {selection?.kind === 'squad' ? selectionText(selection) : 'click a squad'}
        </div>
      )}
      <div
        data-testid="squad-counts"
        data-moving={squads.moving}
        data-in-contact={squads.inContact}
        data-routed={squads.routed}
        data-garrisoned={squads.garrisoned}
      >
        {countsText(squads)}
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
    </>
  );
}
