import type { Template } from '../doc/templates';
import type { EditorActions } from './actions';

type Props = { template: Template; actions: EditorActions };

/** The picked tracing image: how strongly it shows, how wide and turned it is, and a scale
 * set from two points a known distance apart. */
export function TemplateInspector({ template: t, actions }: Props) {
  const set = (change: Partial<Template>) => actions.onTemplate(t.id, (x) => ({ ...x, ...change }));
  return (
    <section className="ed-panel ed-inspector" aria-label="Inspector">
      <h2>
        Template <span className="ed-id">{t.id}</span>
      </h2>
      <p className="ed-hint">{t.file}</p>
      <label className="ed-field">
        <span>Opacity</span>
        <input type="range" min={0.05} max={1} step={0.05} value={t.opacity} onChange={(e) => set({ opacity: Number(e.target.value) })} />
      </label>
      <label className="ed-field">
        <span>Width (m)</span>
        <input type="number" min={1} step="any" value={Math.round(t.width * 10) / 10} onChange={(e) => Number(e.target.value) > 0 && set({ width: Number(e.target.value) })} />
      </label>
      <label className="ed-field">
        <span>Angle (°)</span>
        <input type="number" step="any" value={t.angle} onChange={(e) => e.target.value !== '' && set({ angle: Number(e.target.value) })} />
      </label>
      <div className="ed-buttons">
        <button type="button" className="btn btn-secondary" disabled={t.locked} onClick={() => actions.onTwoPointScale()}>
          Scale by two points
        </button>
        <button type="button" className="btn btn-quiet" onClick={() => actions.onRemoveTemplate(t.id)}>
          Remove
        </button>
      </div>
      <p className="ed-hint">Drag the image to move it, a corner to scale it. Lock it in Layers once it fits.</p>
    </section>
  );
}
