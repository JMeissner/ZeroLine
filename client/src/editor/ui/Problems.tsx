import type { Problem } from '../../bridge/mapSource';
import type { Compiled } from '../../bridge/MapCompileClient';
import { LISTS, type ListName } from '../doc/doc';
import type { EditorActions } from './actions';

type Props = { compiled: Compiled | undefined; stale: boolean; actions: EditorActions };

/** Every problem the compiler found, as `harness map check` prints it. A click shows it. */
export function Problems({ compiled, stale, actions }: Props) {
  const lines = compiled?.kind === 'compiled' ? compiled.result.report : [];
  const problems: readonly Problem[] = compiled?.kind === 'compiled' ? compiled.result.problems : [];
  const errors = problems.filter((p) => p.severity === 'error').length;
  const summary =
    compiled === undefined
      ? 'Checking…'
      : compiled.kind === 'failed'
        ? `Can't check: ${compiled.message}`
        : problems.length === 0
          ? 'No problems'
          : `${errors} errors, ${problems.length - errors} warnings`;
  const show = (p: Problem) => {
    const first = p.features[0];
    const list = (LISTS as readonly string[]).includes(p.place) ? (p.place as ListName) : undefined;
    if (first && list) {
      const keys = p.features.map((f) => ({ list, id: f.id }));
      actions.onSelect(keys);
      actions.onLook({ key: keys[0] ?? { list, id: first.id } });
    } else if (p.at) actions.onLook({ at: p.at });
  };
  return (
    <section className="ed-panel ed-problems" aria-label="Problems">
      <h2>
        Problems <span className="ed-count">{summary}</span>
        {compiled?.kind === 'compiled' && <span className="ed-stale"> · {Math.round(compiled.ms)} ms</span>}
        {stale && <span className="ed-stale"> · checking…</span>}
      </h2>
      <ul>
        {problems.map((p, i) => (
          <li key={i} className={`ed-problem ed-${p.severity}`}>
            <button type="button" onClick={() => show(p)}>
              {lines[i] ?? p.message}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
