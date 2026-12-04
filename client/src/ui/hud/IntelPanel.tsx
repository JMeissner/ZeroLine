import { useViewModel } from '../../state/store';
import { Panel } from '../kit/Panel';

/** Prep, bottom right: the enemy's first wave in words, a row per road (red where armor
 * comes). The same facts as the approach arrows on the map. */
export function IntelPanel() {
  const intel = useViewModel((vm) => vm.prepIntel);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (!intel || phase !== 'prep') return null;
  return (
    <Panel label="Intel" className="intel-panel" data-testid="intel" data-tutorial="intel">
      <span className="panel-title">Intel</span>
      <span className="muted">{intel.summary}</span>
      {intel.roads.map((r) => (
        <div key={r.road} className="intel-road">
          <b>{r.road}</b>
          <span className={r.armor ? 'armor' : 'muted'}>{r.what}</span>
        </div>
      ))}
    </Panel>
  );
}
