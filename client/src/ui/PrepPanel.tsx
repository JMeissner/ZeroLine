import { type MissionView, type PaletteItem, type SelectionView, type ToolChoice, type ToolState, useViewModel } from '../state/store';

export type PrepPanelProps = {
  /** Picks a unit or structure from the palette (again: puts it away). Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  /** Ends prep. Wired in app/. */
  onStart: () => void;
};

const count = (n: number) => n.toLocaleString('en-US');

/** `Budget 1,240 / 2,000`. */
export function budgetText(m: Pick<MissionView, 'budget' | 'total'>): string {
  return `Budget ${count(m.budget)} / ${count(m.total)}`;
}

/** What to do with the selection. */
export function selectedText(s: SelectionView): string {
  switch (s.kind) {
    case 'squad':
      return `${s.unit} · click a zone or building, or drag a zone · Delete sells it`;
    case 'zone':
      return `Zone · ${s.squads === 1 ? '1 squad' : `${s.squads} squads`} · Delete erases it`;
    case 'structure':
      return `${s.name} · Delete sells it`;
  }
}

function Item({
  item,
  active,
  budget,
  onPick,
}: {
  item: PaletteItem;
  active: boolean;
  budget: number;
  onPick: () => void;
}) {
  return (
    <button type="button" className="palette-item" aria-pressed={active} disabled={item.cost > budget} onClick={onPick}>
      <span>{item.name}</span>
      <span className="cost">{item.cost}</span>
    </button>
  );
}

function hint(tool: ToolState): string | undefined {
  switch (tool.kind) {
    case 'deploy':
      return 'Drag a zone, or click a zone or building';
    case 'build':
      return 'Click to place · R turns it';
    default:
      return undefined;
  }
}

/** Prep: the budget, what's for sale (dimmed when it's too dear), the start button, and
 * why the last order was refused. */
export function PrepPanel({ onTool, onStart }: PrepPanelProps) {
  const mission = useViewModel((vm) => vm.mission);
  const tool = useViewModel((vm) => vm.tool);
  const notice = useViewModel((vm) => vm.notice);
  const selection = useViewModel((vm) => vm.selection);
  if (mission?.phase !== 'prep') return null;
  const line = notice ?? (selection ? selectedText(selection) : hint(tool));

  return (
    <div className="prep-panel" data-testid="prep-panel">
      <div className="budget" data-testid="budget" data-budget={mission.budget} data-zones={mission.zones}>
        {budgetText(mission)}
      </div>
      <div className="palette" role="group" aria-label="Units">
        {mission.units.map((item) => (
          <Item
            key={item.index}
            item={item}
            budget={mission.budget}
            active={tool.kind === 'deploy' && tool.unit === item.index}
            onPick={() => onTool({ kind: 'deploy', unit: item.index })}
          />
        ))}
      </div>
      <div className="palette" role="group" aria-label="Structures">
        {mission.structures.map((item) => (
          <Item
            key={item.index}
            item={item}
            budget={mission.budget}
            active={tool.kind === 'build' && tool.structure === item.index}
            onPick={() => onTool({ kind: 'build', structure: item.index })}
          />
        ))}
      </div>
      <button type="button" className="start" onClick={onStart}>
        Start assault
      </button>
      <div className={notice ? 'notice refused' : 'notice'} data-testid="notice">
        {line ?? ' '}
      </div>
    </div>
  );
}
