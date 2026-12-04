import type { SquadStatus } from '../../bridge/snapshot';
import { KEYS } from '../../state/keys';
import { type SquadSelection, useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { Meter } from '../kit/Meter';
import { Panel } from '../kit/Panel';
import { Pips } from '../kit/Pips';
import { UnitSymbol } from '../kit/UnitSymbol';

/** The status tag: its words and its look (warn for pinned, red for routed). */
const STATUS: Record<SquadStatus, { text: string; tone: 'warn' | 'bad' | 'plain' }> = {
  holding: { text: 'Holding', tone: 'plain' },
  moving: { text: 'Moving', tone: 'plain' },
  arrived: { text: 'Holding', tone: 'plain' },
  noRoute: { text: 'No route', tone: 'warn' },
  inContact: { text: 'In contact', tone: 'plain' },
  assaulting: { text: 'Assaulting', tone: 'plain' },
  fallingBack: { text: 'Falling back', tone: 'warn' },
  routed: { text: 'Routed', tone: 'bad' },
  garrisoned: { text: 'Garrisoned', tone: 'plain' },
  pinned: { text: 'Pinned', tone: 'warn' },
  unknown: { text: 'Seen', tone: 'plain' },
};

export function statusTag(status: SquadStatus): { text: string; tone: 'warn' | 'bad' | 'plain' } {
  return STATUS[status];
}

export type SquadPanelProps = {
  onHold: () => void;
  /** What the next click on open ground orders. */
  onArm: (order: 'advance' | 'assault') => void;
};

function Squad({ s, onHold, onArm }: { s: SquadSelection } & SquadPanelProps) {
  const tag = statusTag(s.status);
  return (
    <>
      <div className="squad-head">
        <UnitSymbol unit={s.unitId} side={s.side} fill="tint" />
        <b>{s.name}</b>
        {s.sector && <span className="muted">{s.sector}</span>}
        <span className={`tag tag-${tag.tone}`} data-testid="squad-status">
          {tag.text}
        </span>
      </div>
      <div className="squad-stats muted">
        <span>Soldiers</span>
        <Pips label={`${s.alive} of ${s.size} soldiers`} count={s.size} filled={s.alive} tone={s.side === 'defender' ? 'def' : 'att'} shape="soldiers" />
        <span className="value tabular">
          {s.alive}/{s.size}
        </span>
        <span>Suppressed</span>
        <Meter label="Suppressed" value={s.suppression} tone="warn" />
        <span className="value tabular">{Math.round(s.suppression * 100)}%</span>
        {s.own && (
          <>
            <span>Morale</span>
            <Meter label="Morale" value={s.morale} tone="def" />
            <span className="value tabular">{Math.round(s.morale * 100)}%</span>
          </>
        )}
      </div>
      {s.own && (
        <div className="orders" role="group" aria-label="Orders">
          <Button keyHint={KEYS.hold} onClick={onHold}>
            Hold
          </Button>
          <Button aria-pressed={s.next === 'advance'} onClick={() => onArm('advance')}>
            Advance
          </Button>
          <Button aria-pressed={s.next === 'assault'} onClick={() => onArm('assault')}>
            Assault
          </Button>
        </div>
      )}
    </>
  );
}

/** In the assault, bottom left: the selected squad (its unit, number, sector and status, its
 * soldiers, suppression and morale) and its orders: Hold, and whether the next click
 * advances or assaults (Shift-click assaults either way). A zone or structure in one line. */
export function SquadPanel({ onHold, onArm }: SquadPanelProps) {
  const selection = useViewModel((vm) => vm.selection);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (phase !== 'assault') return null;
  return (
    <Panel label="Selected" className="squad-panel" data-testid="squad-panel" data-tutorial="squad">
      {selection?.kind === 'squad' ? (
        <Squad s={selection} onHold={onHold} onArm={onArm} />
      ) : selection?.kind === 'zone' ? (
        <span>Zone · {selection.squads === 1 ? '1 squad' : `${selection.squads} squads`}</span>
      ) : selection?.kind === 'structure' ? (
        <span>{selection.name}</span>
      ) : (
        <span className="muted">Click one of your squads to give it orders.</span>
      )}
    </Panel>
  );
}
