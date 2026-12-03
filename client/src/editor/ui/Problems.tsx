import type { MissionProblem, Problem } from '../../bridge/mapSource';
import type { Compiled } from '../../bridge/MapCompileClient';
import { LISTS, type ListName } from '../doc/doc';
import type { EditorActions } from './actions';

type Props = {
  compiled: Compiled | undefined;
  stale: boolean;
  /** The map's missions checked against its latest build, by id. */
  missions: Readonly<Record<string, readonly MissionProblem[]>>;
  actions: EditorActions;
};

/** Every problem the compiler found, as `harness map check` prints it, and below them what
 * the map's edits do to its missions (a sector merged away, an entry renamed). A click shows
 * a problem. */
export function Problems({ compiled, stale, missions, actions }: Props) {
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
  const broken = Object.entries(missions).filter(([, list]) => list.some((p) => p.severity === 'error'));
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
      {broken.length > 0 && (
        <div aria-label="Missions">
          <h3>Missions</h3>
          <ul>
            {broken.flatMap(([id, list]) =>
              list
                .filter((p) => p.severity === 'error')
                .map((p, i) => (
                  <li key={`${id}-${i}`} className="ed-problem ed-error">
                    <button type="button" onClick={() => actions.onMode('missions')}>
                      {id} › {p.field}: {p.message}
                    </button>
                  </li>
                )),
            )}
          </ul>
        </div>
      )}
    </section>
  );
}
