import { useEffect, useRef, useState } from 'react';
import { type SectorState, useViewModel } from '../../state/store';
import { Meter } from '../kit/Meter';
import { Panel } from '../kit/Panel';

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

/** In the assault, right, under the minimap: how many sectors the player holds, and each
 * sector's holder (the ones to keep marked); on a large map a strip of squares, with rows
 * for the ones to keep and the contested. */
export function SectorsPanel() {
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
    <Panel label="Sectors" className="sectors-panel" data-testid="sectors-held" data-held={held} data-tutorial="sectors">
      <div className="sectors-head">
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
    </Panel>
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

/** In the assault, right, under the sectors: the enemy's momentum, ▲ for a moment after it
 * rose. */
export function MomentumPanel() {
  const momentum = useViewModel((vm) => vm.mission?.momentum);
  const phase = useViewModel((vm) => vm.mission?.phase);
  const rising = useRising(momentum ?? 0);
  if (momentum === undefined || phase !== 'assault') return null;
  const percent = Math.round(momentum * 100);
  return (
    <Panel label="Momentum" className={rising ? 'momentum-panel rising' : 'momentum-panel'} data-testid="momentum" data-momentum={percent}>
      <div className="momentum-head">
        <span className="divider">Enemy momentum</span>
        <span className="momentum-value tabular">
          {percent}%{rising ? ' ▲' : ''}
        </span>
      </div>
      <Meter label="Enemy momentum" value={momentum} tone="att" />
    </Panel>
  );
}
