import type { ToolChoice } from '../doc/store';
import type { EditorActions } from './actions';
import { CAMERA, FILES, MODIFIERS, TOOL_HELP } from './helpText';
import { TOOL_KEYS } from './Toolbar';

/** Every tool and its key, the modifiers, the camera and the file shortcuts. */
export function Help({ actions }: { actions: EditorActions }) {
  const keyOf = (kind: ToolChoice['kind']) =>
    Object.entries(TOOL_KEYS)
      .find(([, c]) => c.kind === kind)?.[0]
      ?.toUpperCase();
  const table = (rows: readonly [string, string][]) => (
    <table>
      <tbody>
        {rows.map(([k, v]) => (
          <tr key={k}>
            <th>
              <kbd>{k}</kbd>
            </th>
            <td>{v}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
  return (
    <div className="ed-veil" onClick={() => actions.onDialog('none')}>
      <section className="ed-panel ed-dialog ed-dialog-wide ed-help" aria-label="Help" onClick={(e) => e.stopPropagation()}>
        <h2>Help</h2>
        <h3>Tools</h3>
        {table((Object.keys(TOOL_HELP) as ToolChoice['kind'][]).map((kind) => [keyOf(kind) ?? '', TOOL_HELP[kind]]))}
        <h3>Keys and modifiers</h3>
        {table(MODIFIERS)}
        <h3>Camera</h3>
        {table(CAMERA)}
        <h3>Files</h3>
        {table(FILES)}
        <div className="ed-buttons">
          <button type="button" className="btn btn-primary" autoFocus onClick={() => actions.onDialog('none')}>
            Close
          </button>
        </div>
      </section>
    </div>
  );
}
