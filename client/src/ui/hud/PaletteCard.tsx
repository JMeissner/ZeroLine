import { useViewModel } from '../../state/store';
import { Panel } from '../kit/Panel';

/** Next to the Build panel (prep) or the Recruit panel (the assault): the picked unit's or structure's card, what it's for, its
 * numbers, what it's good against and what beats it. Nothing while nothing is picked. */
export function PaletteCard() {
  const item = useViewModel((vm) => {
    const tool = vm.tool;
    if (tool.kind === 'deploy' || tool.kind === 'recruit') return vm.mission?.units.find((u) => u.index === tool.unit);
    if (tool.kind === 'build') return vm.mission?.structures.find((s) => s.index === tool.structure);
    return undefined;
  });
  if (!item) return null;
  const { card } = item;
  return (
    <Panel label="Card" className="palette-card" data-testid="palette-card">
      <span className="panel-title">{item.name}</span>
      {card.role && <span className="card-role">{card.role}</span>}
      <dl className="card-stats">
        {card.stats.map((s) => (
          <div key={s.label}>
            <dt>{s.label}</dt>
            <dd className="tabular">{s.value}</dd>
          </div>
        ))}
      </dl>
      {card.strong.length > 0 && <Words heading="Effective against" words={card.strong} kind="strong" />}
      {card.weak.length > 0 && <Words heading="Weaknesses" words={card.weak} kind="weak" />}
    </Panel>
  );
}

function Words({ heading, words, kind }: { heading: string; words: string[]; kind: 'strong' | 'weak' }) {
  return (
    <div className={`card-words ${kind}`}>
      <span className="panel-heading">{heading}</span>
      <ul>
        {words.map((w) => (
          <li key={w}>{w}</li>
        ))}
      </ul>
    </div>
  );
}
