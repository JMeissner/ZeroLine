import type { MissionProblem } from '../../bridge/mapSource';
import type { MapDef, MissionSetup } from '../../bridge/protocol';
import type { MissionFile } from '../doc/store';
import type { MissionEntry } from '../files';
import type { EditorActions } from './actions';
import { MissionForm } from './MissionForm';

type Props = {
  missions: readonly MissionEntry[];
  file: MissionFile;
  doc: MissionSetup | undefined;
  dirty: boolean;
  problems: readonly MissionProblem[];
  /** The latest build, for the entries and sectors the form offers. */
  map: MapDef | undefined;
  actions: EditorActions;
};

/** Missions mode's side: the map's missions, the open one's form, and its problems. */
export function MissionPanel({ missions, file, doc, dirty, problems, map, actions }: Props) {
  const openId = file.kind === 'open' ? file.id : undefined;
  return (
    <>
      <section className="ed-panel ed-missions" aria-label="Missions">
        <h2>
          Missions <span className="ed-count">{missions.length}</span>
        </h2>
        <ul>
          {missions.map((m) => (
            <li key={m.id} aria-selected={m.id === openId}>
              <button type="button" className="ed-feature" onClick={() => actions.onOpenMission(m.id)}>
                <span className="ed-id">{m.id}</span> {m.name}
              </button>
              <span className="ed-order">
                <button type="button" title="Duplicate" onClick={() => actions.onDuplicateMission(m.id)}>
                  copy
                </button>
                <button type="button" title="Delete" onClick={() => actions.onDeleteMission(m.id)}>
                  ×
                </button>
              </span>
            </li>
          ))}
        </ul>
        <div className="ed-buttons">
          <button type="button" className="btn btn-secondary" onClick={() => actions.onNewMission()}>
            New mission
          </button>
          {openId !== undefined && (
            <>
              <button type="button" className="btn btn-secondary" disabled={!dirty} onClick={() => actions.onSaveMission()}>
                {dirty ? 'Save mission' : 'Saved'}
              </button>
              <button type="button" className="btn btn-primary" onClick={() => actions.onTestPlayMission()}>
                Test play mission
              </button>
            </>
          )}
        </div>
      </section>
      {doc && map && <MissionForm doc={doc} map={map} actions={actions} />}
      {doc && <MissionProblems problems={problems} />}
    </>
  );
}

/** The open mission's problems by field; a click puts the cursor in the field. */
function MissionProblems({ problems }: { problems: readonly MissionProblem[] }) {
  const errors = problems.filter((p) => p.severity === 'error').length;
  const focus = (field: string) => {
    // The deepest form field whose path starts the problem's (`attack.waves[1]…`).
    const fields = [...document.querySelectorAll<HTMLElement>('[data-field]')];
    const best = fields
      .filter((f) => field.startsWith(f.dataset.field ?? '\u0000'))
      .sort((a, b) => (b.dataset.field?.length ?? 0) - (a.dataset.field?.length ?? 0))[0];
    best?.focus();
    best?.scrollIntoView({ block: 'center' });
  };
  return (
    <section className="ed-panel ed-problems" aria-label="Mission problems">
      <h2>
        Problems <span className="ed-count">{problems.length === 0 ? 'No problems' : `${errors} errors, ${problems.length - errors} warnings`}</span>
      </h2>
      <ul>
        {problems.map((p, i) => (
          <li key={i} className={`ed-problem ed-${p.severity}`}>
            <button type="button" onClick={() => focus(p.field)}>
              {p.field ? `${p.field}: ` : ''}
              {p.message}
              {p.hint ? ` (${p.hint})` : ''}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
