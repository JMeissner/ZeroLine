import { useState } from 'react';
import { FILE_NAME, sizeProblem, titleOf } from '../doc/newMap';
import type { EditorActions } from './actions';

type Props = { files: readonly string[]; actions: EditorActions };

/** Name, size and base height of a new map. */
export function NewMapDialog({ files, actions }: Props) {
  const [file, setFile] = useState('');
  const [width, setWidth] = useState(640);
  const [height, setHeight] = useState(400);
  const [elevation, setElevation] = useState(100);
  const fileProblem = !FILE_NAME.test(file) ? 'lowercase words joined by -' : files.includes(file) ? 'a map with this name exists' : undefined;
  const widthProblem = sizeProblem(width);
  const heightProblem = sizeProblem(height);
  const ok = !fileProblem && !widthProblem && !heightProblem;
  return (
    <div className="ed-veil">
      <form
        className="ed-panel ed-dialog"
        aria-label="New map"
        onSubmit={(e) => {
          e.preventDefault();
          if (ok) actions.onNew({ file, title: titleOf(file), width, height, elevation });
        }}
      >
        <h2>New map</h2>
        <label className="ed-field">
          <span>File name</span>
          <input type="text" autoFocus value={file} placeholder="my-map" onChange={(e) => setFile(e.target.value.trim())} />
        </label>
        {file !== '' && fileProblem && <p className="ed-error">{fileProblem}</p>}
        <label className="ed-field">
          <span>Width (m)</span>
          <input type="number" step={2} value={width} onChange={(e) => setWidth(Number(e.target.value))} />
        </label>
        {widthProblem && <p className="ed-error">Width: {widthProblem}</p>}
        <label className="ed-field">
          <span>Height (m)</span>
          <input type="number" step={2} value={height} onChange={(e) => setHeight(Number(e.target.value))} />
        </label>
        {heightProblem && <p className="ed-error">Height: {heightProblem}</p>}
        <label className="ed-field">
          <span>Elevation (m)</span>
          <input type="number" value={elevation} onChange={(e) => setElevation(Number(e.target.value))} />
        </label>
        <div className="ed-buttons">
          <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('none')}>
            Cancel
          </button>
          <button type="submit" className="btn btn-primary" disabled={!ok}>
            Create
          </button>
        </div>
      </form>
    </div>
  );
}
