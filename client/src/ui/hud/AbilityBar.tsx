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

/** The tile's second line: ready or the countdown (or why it can't be cast), its buildings
 * ready of standing with the ammo, and its cost. */
export function abilityStatus(item: AbilityItem): string {
  const when = item.blocked ?? (item.readySeconds > 0 ? `Ready in ${countdownText(item.readySeconds)}` : 'Ready');
  const assets = assetsText(item);
  return [when, assets, item.cost > 0 ? `${item.cost} CP` : undefined].filter(Boolean).join(' · ');
}

/** What an armed airlift waits for (plan M22). */
const STEP = { squad: 'Pick a squad', spot: 'Pick the spot' } as const;

function Ability({ item, hotkey, points, armed, step, onPick }: { item: AbilityItem; hotkey: string; points: number; armed: boolean; step: 'squad' | 'spot' | undefined; onPick: () => void }) {
  const affordable = item.cost <= points && item.blocked === undefined;
  const ready = item.readySeconds === 0 && item.blocked === undefined;
  const className = ['ability', affordable ? '' : 'unaffordable', ready ? '' : 'cooling'].filter(Boolean).join(' ');
  const charged = item.cooldown > 0 ? 1 - Math.min(1, item.readySeconds / item.cooldown) : 1;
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
      <span className="ability-icon">
        <Icon name={abilityIcon(item.id)} size={18} />
      </span>
      <span className="ability-text">
        <span className="ability-name">{item.name}</span>
        <span className="ability-status tabular">{step ? STEP[step] : abilityStatus(item)}</span>
      </span>
      <span className="ability-key">
        <Kbd>{hotkey}</Kbd>
      </span>
      {item.blocked === undefined && item.readySeconds > 0 && (
        <span className="ability-charge" aria-hidden="true">
          <span style={{ width: `${Math.round(charged * 100)}%` }} />
        </span>
      )}
    </button>
  );
}

/** In the assault, bottom center: one tile per ability with its icon, its name, a line with
 * ready or the countdown, its buildings ready of standing, the ammo left and its cost (if it
 * has one), and its key; while an airlift is aimed, what to click next; a bar filling while it reloads; amber while it's aimed; dimmed, with the reason as its title,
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
          step={tool.kind === 'ability' && tool.ability === item.index ? tool.step : undefined}
          onPick={() => onTool({ kind: 'ability', ability: item.index })}
        />
      ))}
    </Panel>
  );
}
