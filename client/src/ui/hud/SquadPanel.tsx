import type { SquadStatus } from '../../bridge/snapshot';
import { KEYS } from '../../state/keys';
import { type SquadSelection, type ToolChoice, useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { Meter } from '../kit/Meter';
import { Panel } from '../kit/Panel';
import { Pips } from '../kit/Pips';
import { UnitSymbol } from '../kit/UnitSymbol';

type StatusTag = { text: string; tone: 'warn' | 'bad' | 'plain'; why: string };

/** The status tag: its words, its look (warn for pinned, red for routed), and why the squad
 * does what it does (when it stops, when it moves on). */
const STATUS: Record<SquadStatus, StatusTag> = {
  holding: { text: 'Holding', tone: 'plain', why: 'Holds its position.' },
  moving: { text: 'Moving', tone: 'plain', why: 'On its way. Stops to fight if fired on.' },
  arrived: { text: 'Holding', tone: 'plain', why: 'At its position. Holds there.' },
  noRoute: { text: 'No route', tone: 'warn', why: 'Can’t get there from here.' },
  inContact: { text: 'In contact', tone: 'plain', why: 'Stopped to fight. Moves on once the fire dies down.' },
  assaulting: { text: 'Assaulting', tone: 'plain', why: 'Charging. Doesn’t stop under fire.' },
  fallingBack: { text: 'Falling back', tone: 'warn', why: 'Morale low. Pulls back, then returns.' },
  routed: { text: 'Routed', tone: 'bad', why: 'Broken. Runs to the rear until it rallies.' },
  garrisoned: { text: 'Garrisoned', tone: 'plain', why: 'In a building. Takes fire and losses better.' },
  pinned: { text: 'Pinned', tone: 'warn', why: 'Under heavy fire. Can’t move until it eases.' },
  building: { text: 'Building', tone: 'plain', why: 'Digging in, cell by cell. Stops when pinned.' },
  unknown: { text: 'Seen', tone: 'plain', why: '' },
};

export function statusTag(status: SquadStatus): StatusTag {
  return STATUS[status];
}

export type SquadPanelProps = {
  onHold: () => void;
  /** What the next click on open ground orders. */
  onArm: (order: 'advance' | 'assault') => void;
  /** Engineers: lay out a line to build. */
  onTool: (tool: ToolChoice) => void;
};

function Squad({ s, onHold, onArm, onTool }: { s: SquadSelection } & SquadPanelProps) {
  const tag = statusTag(s.status);
  const tool = useViewModel((vm) => vm.tool);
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
      {tag.why && (
        <span className="squad-why muted" data-testid="squad-why">
          {tag.why}
        </span>
      )}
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
      {s.own && s.moves && (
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
      {s.builds.length > 0 && (
        <div className="orders builds" role="group" aria-label="Build">
          {s.builds.map((b) => (
            <Button
              key={b.structure}
              aria-pressed={tool.kind === 'construct' && tool.structure === b.structure}
              title={
                b.per === 'cell'
                  ? `Drag on the map to lay it out; they dig ${Math.round(b.seconds)} s a cell. Click a site to build on.`
                  : `Click on the map to place it; they lay it in ${Math.round(b.seconds)} s. Click a site to build on.`
              }
              onClick={() => onTool({ kind: 'construct', structure: b.structure })}
            >
              <span>{b.name}</span>
              <span className="build-time tabular">{b.per === 'cell' ? `${Math.round(b.seconds)} s a cell` : `${Math.round(b.seconds)} s`}</span>
            </Button>
          ))}
        </div>
      )}
    </>
  );
}

/** In the assault, bottom left: the selected squad (its unit, number, sector and status, its
 * soldiers, suppression and morale) and its orders: Hold, and whether the next click
 * advances or assaults (Shift-click assaults either way); engineers also get what they can
 * build, with how long a cell takes them. A zone or structure in one line. */
export function SquadPanel({ onHold, onArm, onTool }: SquadPanelProps) {
  const selection = useViewModel((vm) => vm.selection);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (phase !== 'assault') return null;
  return (
    <Panel label="Selected" className="squad-panel" data-testid="squad-panel" data-tutorial="squad">
      {selection?.kind === 'squad' ? (
        <Squad s={selection} onHold={onHold} onArm={onArm} onTool={onTool} />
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
