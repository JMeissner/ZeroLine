import { slotKey } from '../../state/keys';
import { type PaletteItem, type ToolChoice, useViewModel } from '../../state/store';
import { count } from '../format';
import { Button } from '../kit/Button';
import { Panel } from '../kit/Panel';
import { type Offer, PaletteRow } from './PaletteRow';

/** What prep offers: what the budget pays for and the mission's limit leaves room for. */
function offerOf({ cost, limit }: PaletteItem, budget: number): Offer {
  if (limit && limit.have >= limit.most) return { kind: 'barred', why: `All ${limit.most} placed` };
  return cost > budget ? { kind: 'barred', why: undefined } : { kind: 'ready' };
}

export type BuildPanelProps = {
  /** Picks a unit or structure (again: puts it away). Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  onLoadExample: () => void;
  onClear: () => void;
};

/** Prep, top left: one panel, the units and the structures for sale under their dividers
 * (dimmed when too dear), each with its key; what's placed and what it cost; Load example defense (when the mission has one) and
 * Clear (not in the tutorial, whose cards build the defense). */
export function BuildPanel({ onTool, onLoadExample, onClear }: BuildPanelProps) {
  const mission = useViewModel((vm) => vm.mission);
  const tool = useViewModel((vm) => vm.tool);
  const example = useViewModel((vm) => {
    const screen = vm.screen;
    return screen.kind === 'battle' && vm.missions.some((m) => m.id === screen.mission && m.example);
  });
  const tutorial = useViewModel((vm) => vm.screen.kind === 'battle' && vm.screen.mode === 'tutorial');
  if (mission?.phase !== 'prep') return null;
  const { placed } = mission;
  return (
    <Panel label="Build" className="build-panel" data-testid="prep-panel">
      <span className="build-title">Build</span>
      <span className="divider">Units</span>
      <div className="palette" role="group" aria-label="Units">
        {mission.units.map((item, i) => (
          <PaletteRow
            key={item.index}
            kind="unit"
            item={item}
            keyHint={slotKey(i)}
            offer={offerOf(item, mission.budget)}
            active={tool.kind === 'deploy' && tool.unit === item.index}
            onPick={() => onTool({ kind: 'deploy', unit: item.index })}
          />
        ))}
      </div>
      <span className="divider">Structures</span>
      <div className="palette" role="group" aria-label="Structures">
        {mission.structures.map((item, i) => (
          <PaletteRow
            key={item.index}
            kind="structure"
            item={item}
            keyHint={slotKey(mission.units.length + i)}
            offer={offerOf(item, mission.budget)}
            active={tool.kind === 'build' && tool.structure === item.index}
            onPick={() => onTool({ kind: 'build', structure: item.index })}
          />
        ))}
      </div>
      <div className="placed muted" data-testid="placed">
        <span>
          {placed.squads} {placed.squads === 1 ? 'squad' : 'squads'} placed
        </span>
        <b className="tabular">{count(placed.squadCost)}</b>
        <span>
          {placed.structures} {placed.structures === 1 ? 'structure' : 'structures'} placed
        </span>
        <b className="tabular">{count(placed.structureCost)}</b>
      </div>
      {!tutorial && (
        <div className="build-actions">
          {example && (
            <Button className="grow" onClick={onLoadExample}>
              Load example defense
            </Button>
          )}
          <Button variant="quiet" onClick={onClear} disabled={placed.squads + placed.structures + mission.zones === 0}>
            Clear
          </Button>
        </div>
      )}
    </Panel>
  );
}
