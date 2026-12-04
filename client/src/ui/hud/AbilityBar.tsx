import { slotKey } from '../../state/keys';
import { type AbilityItem, type ToolChoice, useViewModel } from '../../state/store';
import { abilityAnchor } from '../../state/tutorial';
import { countdownText } from '../format';
import { abilityIcon, Icon } from '../kit/Icon';
import { Kbd } from '../kit/Kbd';
import { Panel } from '../kit/Panel';

export type AbilityBarProps = {
  /** Picks an ability's targeting tool (again: puts it away). Wired in app/. */
  onTool: (tool: ToolChoice) => void;
};

function Ability({ item, hotkey, points, armed, onPick }: { item: AbilityItem; hotkey: string; points: number; armed: boolean; onPick: () => void }) {
  const affordable = item.cost <= points;
  const ready = item.readySeconds === 0;
  const className = ['ability', affordable ? '' : 'unaffordable', ready ? '' : 'cooling'].filter(Boolean).join(' ');
  const left = item.cooldown > 0 ? Math.min(1, item.readySeconds / item.cooldown) : 0;
  return (
    <button
      type="button"
      className={className}
      aria-pressed={armed}
      aria-label={`${item.name}, ${item.cost} command points, key ${hotkey}`}
      data-ability={item.index}
      data-ready={ready}
      data-tutorial={abilityAnchor(item.id)}
      onClick={onPick}
    >
      <span className="ability-key">
        <Kbd>{hotkey}</Kbd>
      </span>
      <span className="ability-cost">{item.cost}</span>
      <Icon name={abilityIcon(item.id)} />
      <span className="ability-name">{item.name}</span>
      {!ready && (
        <span className="cooldown" style={{ ['--left' as string]: `${Math.round(left * 100)}%` }}>
          {countdownText(item.readySeconds)}
        </span>
      )}
    </button>
  );
}

/** In the assault, bottom center: one tile per ability with its key, cost and icon; a veil
 * with the countdown while it cools down; amber while it's aimed; dimmed when the points
 * don't cover it. The points themselves are in the top bar. */
export function AbilityBar({ onTool }: AbilityBarProps) {
  const phase = useViewModel((vm) => vm.mission?.phase);
  const command = useViewModel((vm) => vm.command);
  const abilities = useViewModel((vm) => vm.abilities);
  const tool = useViewModel((vm) => vm.tool);
  if (phase !== 'assault' || abilities.length === 0) return null;
  return (
    <Panel label="Abilities" className="ability-bar" data-testid="ability-bar" data-points={command.points} data-tutorial="abilities">
      {abilities.map((item, i) => (
        <Ability
          key={item.index}
          item={item}
          hotkey={slotKey(i)}
          points={command.points}
          armed={tool.kind === 'ability' && tool.ability === item.index}
          onPick={() => onTool({ kind: 'ability', ability: item.index })}
        />
      ))}
    </Panel>
  );
}
