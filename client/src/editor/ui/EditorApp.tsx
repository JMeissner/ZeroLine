import { useState } from 'react';
import { builtMap, currentDoc, currentMission, isDirty, isMissionDirty, type Overlay, useEditor, type View } from '../doc/store';
import type { Range, StyleInfo } from '../doc/style';
import type { EditorActions } from './actions';
import { type Edges, OpenDialog, ResizeDialog, SaveAsDialog } from './dialogs';
import { Help } from './Help';
import { Inspector } from './Inspector';
import { Layers } from './Layers';
import { MissionPanel } from './MissionPanel';
import { NewMapDialog } from './NewMapDialog';
import { Problems } from './Problems';
import { TemplateInspector } from './TemplateInspector';
import { Toolbar } from './Toolbar';

type Props = { style: StyleInfo; ranges: readonly Range[]; actions: EditorActions; onResizeEdges: (edges: Edges | undefined) => void };

const VIEWS: [View, string][] = [
  ['edit', 'Edit'],
  ['grid', 'Sim grid'],
  ['preview', 'Game preview'],
];
const OVERLAYS: [Overlay, string][] = [
  ['problems', 'Problems'],
  ['ids', 'Ids'],
  ['grid', '50 m grid'],
  ['routes', 'Routes'],
  ['vehicles', 'Vehicles'],
];
const NO_EDGES: Edges = { left: 0, top: 0, right: 0, bottom: 0 };

/** The editor's panels around the canvas: the file bar, tools, layers, inspector, problems;
 * in Missions mode the missions, the open one's form and its problems. */
export function EditorApp({ style, ranges, actions, onResizeEdges }: Props) {
  const state = useEditor();
  const doc = currentDoc(state);
  const { file, history } = state;
  const missionsMode = state.mode === 'missions';
  const dirty = isDirty(state);
  const missionDirty = isMissionDirty(state);
  const stale = state.compiled !== undefined && doc !== undefined && state.compiled.source !== doc;
  const built = builtMap(state);
  const [edges, setEdges] = useState<Edges>(NO_EDGES);
  const resizeEdges = (e: Edges) => {
    setEdges(e);
    onResizeEdges(e);
  };
  const picked = state.templates.list.find((t) => t.id === state.templates.selected);
  const undoable = missionsMode ? state.missionHistory : history;
  const hint = state.hint;
  return (
    <div className="ed-app">
      <header className="ed-bar">
        <strong className="ed-title">ZeroLine map editor</strong>
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('open')} title="Open, duplicate, rename or delete a map">
          {file.kind === 'open' ? file.name : 'Open…'}
        </button>
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('new')}>
          New
        </button>
        <button type="button" className="btn btn-secondary" disabled={!dirty} onClick={() => actions.onSave()} title="Save (Ctrl+S)">
          {dirty ? 'Save' : 'Saved'}
        </button>
        <button type="button" className="btn btn-quiet" disabled={file.kind !== 'open'} onClick={() => actions.onDialog('saveAs')} title="Save as (Ctrl+Shift+S)">
          Save as…
        </button>
        <button type="button" className="btn btn-quiet" disabled={!undoable?.past.length} onClick={() => actions.onUndo()} title="Undo (Ctrl+Z)">
          Undo
        </button>
        <button type="button" className="btn btn-quiet" disabled={!undoable?.future.length} onClick={() => actions.onRedo()} title="Redo (Ctrl+Y)">
          Redo
        </button>
        <div className="ed-segmented" role="group" aria-label="Mode">
          <button type="button" aria-pressed={!missionsMode} onClick={() => actions.onMode('map')}>
            Map
          </button>
          <button type="button" aria-pressed={missionsMode} disabled={file.kind !== 'open'} onClick={() => actions.onMode('missions')}>
            Missions
          </button>
        </div>
        <span className="ed-sep" />
        {!missionsMode && (
          <>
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
          </>
        )}
        <span className="ed-sep" />
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('help')} title="Help (?)">
          ?
        </button>
        <button type="button" className="btn btn-primary" disabled={file.kind !== 'open'} onClick={() => actions.onTestPlay()} title="Save, build and play this map">
          Test play
        </button>
      </header>
      <Banners actions={actions} />
      <Toolbar mode={state.mode} tool={state.tool} missionTool={state.missionTool} style={style} ranges={ranges} actions={actions} />
      {doc && !missionsMode && (
        <aside className="ed-side">
          {picked && state.tool.kind === 'template' ? (
            <TemplateInspector template={picked} actions={actions} />
          ) : (
            <Inspector doc={doc} selection={state.selection} style={style} bridges={built?.bridges ?? []} actions={actions} />
          )}
          <Layers doc={doc} selection={state.selection} hidden={state.hidden} locked={state.locked} templates={state.templates} actions={actions} />
          <Problems compiled={state.compiled} stale={stale} missions={state.mapMissionProblems} actions={actions} />
        </aside>
      )}
      {doc && missionsMode && (
        <aside className="ed-side">
          <MissionPanel
            missions={state.missions}
            file={state.mission}
            doc={currentMission(state)}
            dirty={missionDirty}
            problems={state.missionProblems}
            map={built?.map}
            actions={actions}
          />
        </aside>
      )}
      <footer className="ed-status" aria-live="polite">
        <span>{state.status}</span>
        <span className="ed-hint-line">{hint}</span>
        {state.build.kind === 'done' && (
          <span className={state.build.ok ? 'ed-ok' : 'ed-error'} title={state.build.output}>
            {state.build.ok ? 'Built for the game' : 'Build failed (hover for why)'}
          </span>
        )}
      </footer>
      {state.dialog === 'new' && <NewMapDialog files={state.files} actions={actions} />}
      {state.dialog === 'open' && <OpenDialog files={state.files} current={file.kind === 'open' ? file.name : undefined} actions={actions} />}
      {state.dialog === 'saveAs' && file.kind === 'open' && <SaveAsDialog from={file.name} files={state.files} actions={actions} />}
      {state.dialog === 'resize' && doc && <ResizeDialog doc={doc} edges={edges} onEdges={resizeEdges} actions={actions} />}
      {state.dialog === 'help' && <Help actions={actions} />}
    </div>
  );
}

/** File changed on disk, and unsaved edits a closed tab left behind. */
function Banners({ actions }: { actions: EditorActions }) {
  const state = useEditor();
  const { file, mission, recovery } = state;
  return (
    <>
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
      {mission.kind === 'open' && mission.disk.kind === 'changed' && (
        <div className="ed-banner" role="alert">
          The mission changed on disk.
          <button type="button" className="btn btn-secondary" onClick={() => actions.onReloadMission()}>
            Reload
          </button>
          <button type="button" className="btn btn-quiet" onClick={() => actions.onKeepMineMission()}>
            Keep mine
          </button>
        </div>
      )}
      {recovery.kind === 'offered' && (
        <div className="ed-banner" role="alert" aria-label="Unsaved edits">
          Unsaved edits{recovery.what === 'mission' ? ' to the mission' : ''} from {new Date(recovery.at).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })}
          {recovery.diskChanged ? ' (the file has changed since)' : ''}.
          <button type="button" className="btn btn-secondary" onClick={() => (recovery.what === 'map' ? actions.onRestore() : actions.onRestoreMission())}>
            Restore
          </button>
          <button type="button" className="btn btn-quiet" onClick={() => (recovery.what === 'map' ? actions.onDiscard() : actions.onDiscardMission())}>
            Discard
          </button>
        </div>
      )}
    </>
  );
}
