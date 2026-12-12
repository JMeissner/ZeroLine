import { KEYS } from '../../state/keys';
import { canRecruit, type RecruitItem, type ToolChoice, useViewModel } from '../../state/store';
import { Icon } from '../kit/Icon';
import { Kbd } from '../kit/Kbd';
import { Panel } from '../kit/Panel';
import { type Offer, PaletteRow } from './PaletteRow';
import { Supplies } from './Supplies';

export type RecruitPanelProps = {
  /** Picks a unit to buy (again: puts it away). Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  /** Folds the panel to its head, or unfolds it. */
  onToggle: () => void;
};

/** Whether `item` can be bought now. One that can't be can still be picked: its cooldown may
 * end, or the Supplies come in, before the click on the map. */
export function offerOf(item: RecruitItem): Offer {
  if (item.blocked === undefined && item.readySeconds === 0) return { kind: 'ready' };
  return { kind: 'later', why: item.blocked, readySeconds: item.readySeconds, cooldown: item.cooldown };
}

/** In the assault, on the left: prep's Build panel with only what can be bought now, the
 * units (the picked one's card is beside it, as in prep). Its head has the Supplies over the
 * prices, and unfolds it: the assault starts with the head alone. In a battle that sells
 * nothing (and in the tutorial), the head has the Supplies alone, if there are any. */
export function RecruitPanel({ onTool, onToggle }: RecruitPanelProps) {
  const recruiting = useViewModel(canRecruit);
  const open = useViewModel((vm) => vm.recruitPanel === 'shown') && recruiting;
  const recruits = useViewModel((vm) => vm.recruits);
  const tool = useViewModel((vm) => vm.tool);
  const supplied = useViewModel((vm) => vm.supplies.left > 0 || vm.supplies.earned > 0);
  if (!recruiting && !supplied) return null;
  return (
    <Panel label="Recruit" className={open ? 'build-panel recruit-panel' : 'recruit-panel folded'} data-testid="recruit-panel">
      {recruiting ? (
        <button type="button" className="recruit-head" aria-expanded={open} title="Squads come from your command post" onClick={onToggle}>
          <span className="recruit-title">
            <span className="build-title">Recruit</span>
            <Kbd>{KEYS.recruit}</Kbd>
            <Icon name="fold" size={14} />
          </span>
          <Supplies />
        </button>
      ) : (
        <div className="recruit-head">
          <Supplies />
        </div>
      )}
      {open && (
        <>
          <span className="divider">Units</span>
          <div className="palette" role="group" aria-label="Units">
            {recruits.map((item) => (
              <PaletteRow
                key={item.index}
                kind="unit"
                item={item}
                offer={offerOf(item)}
                active={tool.kind === 'recruit' && tool.unit === item.index}
                onPick={() => onTool({ kind: 'recruit', unit: item.index })}
              />
            ))}
          </div>
        </>
      )}
    </Panel>
  );
}
