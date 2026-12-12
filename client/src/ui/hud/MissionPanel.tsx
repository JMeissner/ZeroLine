import { useEffect, useRef, useState } from 'react';
import { type SectorState, useViewModel } from '../../state/store';
import { Meter } from '../kit/Meter';
import { Panel } from '../kit/Panel';

export type MissionPanelProps = {
  /** Centers the camera on a point (m). Wired in app/. */
  onLook: (point: { x: number; y: number }) => void;
};

/** In the assault, right, under the minimap: the mission and its objective, the sectors, and
 * the enemy's momentum. The clock is in the top bar. */
export function MissionPanel({ onLook }: MissionPanelProps) {
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (phase !== 'assault') return null;
  return (
    <Panel label="Mission" className="mission-panel" data-testid="mission-panel">
      <Objective onLook={onLook} />
      <Sectors />
      <Momentum />
    </Panel>
  );
}

const STATE_TEXT = { wired: 'wired', down: 'down' } as const;

/** The mission's name, what it asks, and each bridge with work on it and its wiring: a click
 * on a bridge's row shows it, where its Blow button is once it's wired. */
function Objective({ onLook }: MissionPanelProps) {
  const name = useViewModel((vm) => vm.briefing?.name);
  const objective = useViewModel((vm) => vm.objective);
  if (!objective) return null;
  return (
    <div className="mission-section" data-testid="objective-panel" data-tutorial="objective">
      {name && <span className="panel-title">{name}</span>}
      <span className="muted">{objective.text}</span>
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
    </div>
  );
}

/** How long the momentum reads ▲ after it rose, ms. */
const RISING_MS = 1500;

/** Up to this many sectors get a row each; more (the large maps) get a strip of squares,
 * and rows only for the ones to keep and the contested. */
const ROWS = 10;

type Status = 'held' | 'contested' | 'enemy';

const STATUS_TEXT: Record<Status, string> = { held: 'Held', contested: 'Contested', enemy: 'Enemy' };

function statusOf(sector: SectorState, player: 'attacker' | 'defender'): Status {
  if (sector.contested) return 'contested';
  return sector.holder === player ? 'held' : 'enemy';
}

/** How many sectors the player holds, and each sector's holder (the ones to keep marked); on
 * a large map a strip of squares, with rows for the ones to keep and the contested. */
function Sectors() {
  const sectors = useViewModel((vm) => vm.sectors);
  const keep = useViewModel((vm) => vm.mission?.keep ?? []);
  const player = useViewModel((vm) => (vm.view.kind === 'side' ? vm.view.side : 'defender'));
  if (sectors.length === 0) return null;
  const held = sectors.filter((s) => s.holder === player).length;
  const dense = sectors.length > ROWS;
  const rows = sectors
    .map((s, i) => ({ sector: s, keep: keep.includes(i), status: statusOf(s, player) }))
    .filter((r) => !dense || r.keep || r.status === 'contested');
  return (
    <div className="mission-section" data-testid="sectors-held" data-held={held} data-tutorial="sectors">
      <div className="mission-head">
        <span className="divider">Sectors</span>
        <span className="muted tabular">
          {held} of {sectors.length} held
        </span>
      </div>
      {dense && (
        <span className="squares" role="img" aria-label="Sectors held">
          {sectors.map((s) => (
            <span key={s.name} title={s.name} className={`square ${s.contested ? 'contested' : s.holder}`} />
          ))}
        </span>
      )}
      {rows.length > 0 && (
        <ul className="sector-rows">
          {rows.map((r) => (
            <li key={r.sector.name} className="sector-row">
              <span className="sector-name">{r.sector.name}</span>
              {r.keep && <span className="sector-keep">Keep</span>}
              <span className={`sector-status status-${r.status}`}>{STATUS_TEXT[r.status]}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** Whether `value` rose since the last render; true for `RISING_MS` after it did. */
function useRising(value: number): boolean {
  const last = useRef(value);
  const [rising, setRising] = useState(false);
  useEffect(() => {
    const rose = value > last.current;
    last.current = value;
    if (!rose) return undefined;
    setRising(true);
    const timer = setTimeout(() => setRising(false), RISING_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return rising;
}

/** The enemy's momentum, ▲ for a moment after it rose. */
function Momentum() {
  const momentum = useViewModel((vm) => vm.mission?.momentum);
  const rising = useRising(momentum ?? 0);
  if (momentum === undefined) return null;
  const percent = Math.round(momentum * 100);
  return (
    <div className="mission-section" data-testid="momentum" data-momentum={percent}>
      <div className="mission-head">
        <span className="divider">Enemy momentum</span>
        <span className="momentum-value tabular">
          {percent}%{rising ? ' ▲' : ''}
        </span>
      </div>
      <Meter label="Enemy momentum" value={momentum} tone="att" />
    </div>
  );
}
