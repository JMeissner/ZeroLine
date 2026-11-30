import { type AbilityItem, type CommandInfo, type ToolChoice, useViewModel } from '../state/store';
import { countdownText } from './AssaultBar';

export type AbilityBarProps = {
  /** Picks an ability's targeting tool (again: puts it away). Wired in app/. */
  onTool: (tool: ToolChoice) => void;
};

/** `CP 4/10`. */
export function commandText(command: CommandInfo): string {
  return `CP ${command.points}/${command.max}`;
}

function Ability({
  item,
  hotkey,
  points,
  active,
  onPick,
}: {
  item: AbilityItem;
  hotkey: number;
  points: number;
  active: boolean;
  onPick: () => void;
}) {
  const affordable = item.cost <= points;
  const ready = item.readySeconds === 0;
  const className = ['ability', affordable ? '' : 'unaffordable', ready ? '' : 'cooling'].filter(Boolean).join(' ');
  return (
    <button
      type="button"
      className={className}
      aria-pressed={active}
      data-ability={item.index}
      data-ready={ready}
      title={`${item.name} · ${item.cost} CP · key ${hotkey}`}
      onClick={onPick}
    >
      <span className="hotkey">{hotkey}</span>
      <span className="name">{item.name}</span>
      <span className="cost">{item.cost}</span>
      {!ready && <span className="countdown">{countdownText(item.readySeconds)}</span>}
    </button>
  );
}

/** In the assault, bottom center: the command points (`CP 4/10`, a thin bar filling toward
 * the next) and one button per ability, with its hotkey, cost and cooldown; dimmed when the
 * points don't cover it, pressed while it's being aimed. */
export function AbilityBar({ onTool }: AbilityBarProps) {
  const phase = useViewModel((vm) => vm.mission?.phase);
  const command = useViewModel((vm) => vm.command);
  const abilities = useViewModel((vm) => vm.abilities);
  const tool = useViewModel((vm) => vm.tool);
  if (phase !== 'assault' || abilities.length === 0) return null;
  const percent = Math.round(command.progress * 100);
  return (
    <div className="ability-bar" data-testid="ability-bar" data-points={command.points}>
      <span className="command-points">
        <span className="command-label">{commandText(command)}</span>
        <span className="command-bar" role="meter" aria-label="Next command point" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
          <span className="command-fill" style={{ width: `${percent}%` }} />
        </span>
      </span>
      {abilities.map((item, i) => (
        <Ability
          key={item.index}
          item={item}
          hotkey={i + 1}
          points={command.points}
          active={tool.kind === 'ability' && tool.ability === item.index}
          onPick={() => onTool({ kind: 'ability', ability: item.index })}
        />
      ))}
    </div>
  );
}
