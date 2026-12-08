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

/** What the tile says about its buildings: ready of standing, and the ammo left. */
export function assetsText(item: AbilityItem): string | undefined {
  const a = item.assets;
  if (!a || a.standing === 0) return undefined;
  return a.ammo === undefined ? `${a.ready}/${a.standing}` : `${a.ready}/${a.standing} · ${a.ammo}`;
}

function Ability({ item, hotkey, points, armed, onPick }: { item: AbilityItem; hotkey: string; points: number; armed: boolean; onPick: () => void }) {
  const affordable = item.cost <= points && item.blocked === undefined;
  const ready = item.readySeconds === 0 && item.blocked === undefined;
  const className = ['ability', affordable ? '' : 'unaffordable', ready ? '' : 'cooling'].filter(Boolean).join(' ');
  const left = item.cooldown > 0 ? Math.min(1, item.readySeconds / item.cooldown) : 0;
  const assets = assetsText(item);
  const cost = item.cost > 0 ? `, ${item.cost} command points` : '';
  const ammo = item.assets?.ammo === undefined ? '' : `, ${item.assets.ammo} left`;
  return (
    <button
      type="button"
      className={className}
      aria-pressed={armed}
      aria-label={`${item.name}${cost}${ammo}, key ${hotkey}`}
      title={item.blocked}
      data-ability={item.index}
      data-ready={ready}
      data-blocked={item.blocked}
      data-tutorial={abilityAnchor(item.id)}
      onClick={onPick}
    >
      <span className="ability-key">
        <Kbd>{hotkey}</Kbd>
      </span>
      {item.cost > 0 && <span className="ability-cost">{item.cost}</span>}
      {assets && <span className="ability-assets tabular">{assets}</span>}
      <Icon name={abilityIcon(item.id)} />
      <span className="ability-name">{item.name}</span>
      {item.blocked === undefined && item.readySeconds > 0 && (
        <span className="cooldown" style={{ ['--left' as string]: `${Math.round(left * 100)}%` }}>
          {countdownText(item.readySeconds)}
        </span>
      )}
    </button>
  );
}

/** In the assault, bottom center: one tile per ability with its key, its cost (if it has
 * one), its buildings ready of standing and the ammo left, and its icon; a veil with the
 * countdown while it reloads; amber while it's aimed; dimmed, with the reason as its title,
 * when there's no building or every gun is empty, or the points don't cover it. The points
 * themselves are in the top bar. */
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
