import { slotKey } from '../../state/keys';
import { type PaletteItem, type ToolChoice, useViewModel } from '../../state/store';
import { paletteAnchor } from '../../state/tutorial';
import { count } from '../format';
import { Button } from '../kit/Button';
import { Kbd } from '../kit/Kbd';
import { Panel } from '../kit/Panel';
import { UnitSymbol } from '../kit/UnitSymbol';

/** A structure's swatch, after the design canvas; a plain block for an id without one. */
function Swatch({ id }: { id: string }) {
  return <span className={`swatch swatch-${id}`} aria-hidden="true" />;
}

function Item({
  item,
  keyHint,
  active,
  budget,
  onPick,
  kind,
}: {
  item: PaletteItem;
  keyHint: string;
  active: boolean;
  budget: number;
  onPick: () => void;
  kind: 'unit' | 'structure';
}) {
  const { limit } = item;
  const full = limit !== undefined && limit.have >= limit.most;
  return (
    <button
      type="button"
      className="palette-item"
      aria-pressed={active}
      disabled={item.cost > budget || full}
      title={full ? `All ${limit.most} placed` : undefined}
      onClick={onPick}
      data-tutorial={paletteAnchor(item.id)}
    >
      {kind === 'unit' ? <UnitSymbol unit={item.id} side="defender" /> : <Swatch id={item.id} />}
      <span className="palette-name">
        <b>{item.name}</b>
        {kind === 'unit' && <span className="muted"> {item.soldiers}</span>}
        {limit && (
          <span className="muted tabular" data-testid={`limit-${item.id}`}>
            {' '}
            {limit.have}/{limit.most}
          </span>
        )}
      </span>
      <span className="palette-cost tabular">{item.price}</span>
      <span className="palette-key">
        <Kbd>{keyHint}</Kbd>
      </span>
    </button>
  );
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
          <Item
            key={item.index}
            kind="unit"
            item={item}
            keyHint={slotKey(i)}
            budget={mission.budget}
            active={tool.kind === 'deploy' && tool.unit === item.index}
            onPick={() => onTool({ kind: 'deploy', unit: item.index })}
          />
        ))}
      </div>
      <span className="divider">Structures</span>
      <div className="palette" role="group" aria-label="Structures">
        {mission.structures.map((item, i) => (
          <Item
            key={item.index}
            kind="structure"
            item={item}
            keyHint={slotKey(mission.units.length + i)}
            budget={mission.budget}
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
