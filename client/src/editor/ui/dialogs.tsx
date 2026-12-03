// The file dialogs: Open (with Duplicate, Rename and Delete), Save as, and Resize.
import { useState } from 'react';
import type { Doc } from '../doc/doc';
import { sizeProblem } from '../doc/newMap';
import { type MapEntry, mapPictureUrl } from '../files';
import { nameProblem } from '../mapFile';
import type { EditorActions } from './actions';

/** A modal form on a veil, closed by Cancel. */
function Dialog({ label, actions, onSubmit, children, wide }: { label: string; actions: EditorActions; onSubmit?: () => void; children: React.ReactNode; wide?: boolean }) {
  return (
    <div className="ed-veil">
      <form
        className={`ed-panel ed-dialog${wide ? ' ed-dialog-wide' : ''}`}
        aria-label={label}
        onSubmit={(e) => {
          e.preventDefault();
          onSubmit?.();
        }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') actions.onDialog('none');
        }}
      >
        <h2>{label}</h2>
        {children}
      </form>
    </div>
  );
}

/** A new name for a map, checked as it's typed. */
function NameField({ value, files, onChange, label = 'Name' }: { value: string; files: readonly MapEntry[]; onChange: (v: string) => void; label?: string }) {
  const problem = value === '' ? undefined : nameProblem(value, files);
  return (
    <>
      <label className="ed-field">
        <span>{label}</span>
        <input type="text" autoFocus value={value} placeholder="my-map" onChange={(e) => onChange(e.target.value.trim())} />
      </label>
      {problem && <p className="ed-error">{problem}</p>}
    </>
  );
}

const when = (ms: number) => new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/** Your maps with their picture, last change and missions: open one, or duplicate, rename
 * or delete it. */
export function OpenDialog({ files, current, actions }: { files: readonly MapEntry[]; current: string | undefined; actions: EditorActions }) {
  const [action, setAction] = useState<{ kind: 'none' } | { kind: 'duplicate' | 'rename'; from: string; to: string; missions: boolean } | { kind: 'delete'; name: string }>({ kind: 'none' });
  const sorted = [...files].sort((a, b) => b.modified - a.modified);
  return (
    <Dialog label="Open map" actions={actions} wide>
      {sorted.length === 0 && <p className="ed-hint">No maps yet: make one with New.</p>}
      <ul className="ed-maps">
        {sorted.map((m) => (
          <li key={m.name} aria-current={m.name === current} aria-label={m.name}>
            <img src={mapPictureUrl(m.name, m.modified)} alt="" onError={(e) => (e.currentTarget.style.visibility = 'hidden')} />
            <div className="ed-map-text">
              <strong>{m.name}</strong>
              <span>
                {when(m.modified)} · {m.missions === 1 ? '1 mission' : `${m.missions} missions`}
              </span>
            </div>
            <div className="ed-buttons">
              <button type="button" className="btn btn-primary" onClick={() => actions.onOpen(m.name)}>
                Open
              </button>
              <button type="button" className="btn btn-quiet" onClick={() => setAction({ kind: 'duplicate', from: m.name, to: `${m.name}-2`, missions: true })}>
                Duplicate
              </button>
              <button type="button" className="btn btn-quiet" onClick={() => setAction({ kind: 'rename', from: m.name, to: m.name, missions: false })}>
                Rename
              </button>
              <button type="button" className="btn btn-quiet" onClick={() => setAction({ kind: 'delete', name: m.name })}>
                Delete
              </button>
            </div>
          </li>
        ))}
      </ul>
      {(action.kind === 'duplicate' || action.kind === 'rename') && (
        <div className="ed-subform" role="group" aria-label={action.kind === 'duplicate' ? `Duplicate ${action.from}` : `Rename ${action.from}`}>
          <NameField value={action.to} files={files} label={action.kind === 'duplicate' ? `Copy of ${action.from} as` : `Rename ${action.from} to`} onChange={(to) => setAction({ ...action, to })} />
          {action.kind === 'duplicate' && (
            <label className="ed-check">
              <input type="checkbox" checked={action.missions} onChange={(e) => setAction({ ...action, missions: e.target.checked })} /> Copy missions
            </label>
          )}
          <div className="ed-buttons">
            <button type="button" className="btn btn-quiet" onClick={() => setAction({ kind: 'none' })}>
              Cancel
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={nameProblem(action.to, files) !== undefined}
              onClick={() => {
                if (action.kind === 'duplicate') actions.onDuplicate(action.from, action.to, action.missions);
                else actions.onRename(action.from, action.to);
                setAction({ kind: 'none' });
              }}
            >
              {action.kind === 'duplicate' ? 'Duplicate' : 'Rename'}
            </button>
          </div>
        </div>
      )}
      {action.kind === 'delete' && (
        <div className="ed-subform" role="alertdialog" aria-label={`Delete ${action.name}`}>
          <p>
            Delete <strong>{action.name}</strong>: its source, its built files, its tracing images and{' '}
            {(() => {
              const n = files.find((f) => f.name === action.name)?.missions ?? 0;
              return n === 1 ? 'its mission' : `its ${n} missions`;
            })()}
            ? This can’t be undone.
          </p>
          <div className="ed-buttons">
            <button type="button" className="btn btn-quiet" onClick={() => setAction({ kind: 'none' })}>
              Keep it
            </button>
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => {
                actions.onDeleteMap(action.name);
                setAction({ kind: 'none' });
              }}
            >
              Delete
            </button>
          </div>
        </div>
      )}
      <div className="ed-buttons">
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('none')}>
          Close
        </button>
      </div>
    </Dialog>
  );
}

/** A copy of the open map under a new name, with its unsaved edits, opened. */
export function SaveAsDialog({ from, files, actions }: { from: string; files: readonly MapEntry[]; actions: EditorActions }) {
  const [to, setTo] = useState(`${from}-2`);
  const [missions, setMissions] = useState(true);
  const ok = nameProblem(to, files) === undefined;
  return (
    <Dialog label="Save as" actions={actions} onSubmit={() => ok && actions.onSaveAs(to, missions)}>
      <NameField value={to} files={files} onChange={setTo} />
      <label className="ed-check">
        <input type="checkbox" checked={missions} onChange={(e) => setMissions(e.target.checked)} /> Copy missions
      </label>
      <p className="ed-hint">Unsaved edits go into the copy; {from} stays as it was saved.</p>
      <div className="ed-buttons">
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('none')}>
          Cancel
        </button>
        <button type="submit" className="btn btn-primary" disabled={!ok}>
          Save as
        </button>
      </div>
    </Dialog>
  );
}

export type Edges = { left: number; top: number; right: number; bottom: number };

/** The meters to add at each edge (negative crops); the new bounds show on the map. */
export function ResizeDialog({ doc, edges, onEdges, actions }: { doc: Doc; edges: Edges; onEdges: (e: Edges) => void; actions: EditorActions }) {
  const width = doc.size.width + edges.left + edges.right;
  const height = doc.size.height + edges.top + edges.bottom;
  const problem = sizeProblem(width) ?? sizeProblem(height);
  const offGrid = Object.values(edges).some((v) => Math.abs(v / doc.cellSize - Math.round(v / doc.cellSize)) > 1e-9);
  const field = (side: keyof Edges, label: string) => (
    <label className="ed-field">
      <span>{label}</span>
      <input type="number" step={doc.cellSize} value={edges[side]} onChange={(e) => onEdges({ ...edges, [side]: Number(e.target.value) || 0 })} />
    </label>
  );
  return (
    <Dialog label="Resize" actions={actions} onSubmit={() => !problem && !offGrid && actions.onResize(edges)}>
      <p className="ed-hint">Meters to add at each edge; a negative number crops. Everything moves with the map, its missions too.</p>
      {field('left', 'West (m)')}
      {field('top', 'North (m)')}
      {field('right', 'East (m)')}
      {field('bottom', 'South (m)')}
      <p>
        {doc.size.width} × {doc.size.height} m → {width} × {height} m
      </p>
      {offGrid && <p className="ed-error">Each edge moves by whole {doc.cellSize} m cells.</p>}
      {problem && <p className="ed-error">{problem}</p>}
      <div className="ed-buttons">
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('none')}>
          Cancel
        </button>
        <button type="submit" className="btn btn-primary" disabled={!!problem || offGrid}>
          Resize
        </button>
      </div>
    </Dialog>
  );
}
