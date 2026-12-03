import { currentDoc, isDirty, type Overlay, useEditor, type View } from '../doc/store';
import type { StyleInfo } from '../doc/style';
import type { EditorActions } from './actions';
import { Inspector } from './Inspector';
import { Layers } from './Layers';
import { NewMapDialog } from './NewMapDialog';
import { Problems } from './Problems';
import { Toolbar } from './Toolbar';

type Props = { style: StyleInfo; actions: EditorActions };

const VIEWS: [View, string][] = [
  ['edit', 'Edit'],
  ['grid', 'Sim grid'],
  ['preview', 'Game preview'],
];
const OVERLAYS: [Overlay, string][] = [
  ['problems', 'Problems'],
  ['ids', 'Ids'],
  ['grid', '50 m grid'],
];

/** The editor's panels around the canvas: the file bar, tools, layers, inspector, problems. */
export function EditorApp({ style, actions }: Props) {
  const state = useEditor();
  const doc = currentDoc(state);
  const { file, history } = state;
  const dirty = isDirty(state);
  const stale = state.compiled !== undefined && doc !== undefined && state.compiled.source !== doc;
  return (
    <div className="ed-app">
      <header className="ed-bar">
        <strong className="ed-title">ZeroLine map editor</strong>
        <select aria-label="Open map" value={file.kind === 'open' ? file.name : ''} onChange={(e) => actions.onOpen(e.target.value)}>
          {file.kind === 'none' && <option value="">Open a map…</option>}
          {state.files.map((f) => (
            <option key={f} value={f}>
              {f}
            </option>
          ))}
        </select>
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('new')}>
          New
        </button>
        <button type="button" className="btn btn-secondary" disabled={!dirty} onClick={() => actions.onSave()} title="Save (Ctrl+S)">
          {dirty ? 'Save' : 'Saved'}
        </button>
        <button type="button" className="btn btn-quiet" disabled={!history?.past.length} onClick={() => actions.onUndo()} title="Undo (Ctrl+Z)">
          Undo
        </button>
        <button type="button" className="btn btn-quiet" disabled={!history?.future.length} onClick={() => actions.onRedo()} title="Redo (Ctrl+Y)">
          Redo
        </button>
        <span className="ed-sep" />
        <div className="ed-segmented" role="group" aria-label="View">
          {VIEWS.map(([view, label]) => (
            <button key={view} type="button" aria-pressed={state.view === view} onClick={() => actions.onView(view)}>
              {label}
            </button>
          ))}
        </div>
        <div className="ed-segmented" role="group" aria-label="Overlays">
          {OVERLAYS.map(([overlay, label]) => (
            <button key={overlay} type="button" aria-pressed={state.overlays.includes(overlay)} onClick={() => actions.onOverlay(overlay)}>
              {label}
            </button>
          ))}
        </div>
        <span className="ed-sep" />
        <button type="button" className="btn btn-primary" disabled={file.kind !== 'open'} onClick={() => actions.onTestPlay()} title="Save, build and play this map">
          Test play
        </button>
      </header>
      {file.kind === 'open' && file.disk.kind === 'changed' && (
        <div className="ed-banner" role="alert">
          Changed on disk.
          <button type="button" className="btn btn-secondary" onClick={() => actions.onReload()}>
            Reload
          </button>
          <button type="button" className="btn btn-quiet" onClick={() => actions.onKeepMine()}>
            Keep mine
          </button>
        </div>
      )}
      <Toolbar tool={state.tool} style={style} actions={actions} />
      {doc && (
        <aside className="ed-side">
          <Inspector doc={doc} selection={state.selection} style={style} actions={actions} />
          <Layers doc={doc} selection={state.selection} hidden={state.hidden} locked={state.locked} actions={actions} />
          <Problems compiled={state.compiled} stale={stale} actions={actions} />
        </aside>
      )}
      <footer className="ed-status" aria-live="polite">
        <span>{state.status}</span>
        {state.build.kind === 'done' && (
          <span className={state.build.ok ? 'ed-ok' : 'ed-error'} title={state.build.output}>
            {state.build.ok ? 'Built for the game' : 'Build failed (hover for why)'}
          </span>
        )}
      </footer>
      {state.dialog === 'new' && <NewMapDialog files={state.files} actions={actions} />}
    </div>
  );
}
