import type { ReactNode } from 'react';
import type { DerivedBridge } from '../../bridge/mapSource';
import { type Doc, type Feature, type FeatureKey, isPathList } from '../doc/doc';
import type { StyleInfo } from '../doc/style';
import type { EditorActions } from './actions';
import { RoadBridges } from './RoadBridges';

type Props = {
  doc: Doc;
  selection: readonly FeatureKey[];
  style: StyleInfo;
  /** The bridges the last compile built where roads cross water. */
  bridges: readonly DerivedBridge[];
  actions: EditorActions;
};

/** The picked feature's fields, or the map's own when nothing is picked. */
export function Inspector({ doc, selection, style, bridges, actions }: Props) {
  if (selection.length === 0) {
    return (
      <section className="ed-panel ed-inspector" aria-label="Inspector">
        <h2>Map</h2>
        <Text label="Name" value={doc.name} onChange={(name) => actions.onMap({ name })} />
        <Field label="Size">
          {doc.size.width} × {doc.size.height} m{' '}
          <button type="button" className="btn btn-quiet" onClick={() => actions.onDialog('resize')}>
            Resize…
          </button>
        </Field>
        <NumberField label="Elevation (m)" value={doc.elevation ?? 0} onChange={(elevation) => actions.onMap({ elevation })} />
      </section>
    );
  }
  if (selection.length > 1) {
    const sectors = selection.filter((k) => k.list === 'sectors');
    return (
      <section className="ed-panel ed-inspector" aria-label="Inspector">
        <h2>{selection.length} picked</h2>
        {sectors.length === 2 && sectors.length === selection.length && (
          <button type="button" className="btn btn-secondary" onClick={() => actions.onMerge()}>
            Merge sectors
          </button>
        )}
        <button type="button" className="btn btn-quiet" onClick={() => actions.onDelete()}>
          Delete
        </button>
      </section>
    );
  }
  const [key] = selection;
  const f = key && (doc[key.list] as Feature[]).find((x) => x.id === key.id);
  if (!key || !f) return null;
  const change = (next: Feature) => actions.onChange(key, next);
  const set = <K extends string>(field: K, value: unknown) => change({ ...f, [field]: value } as Feature);
  const unset = (field: string) => {
    const next = { ...f } as Record<string, unknown>;
    delete next[field];
    change(next as unknown as Feature);
  };
  const entries = doc.points.filter((p) => p.kind === 'entry').map((p) => p.name);
  return (
    <section className="ed-panel ed-inspector" aria-label="Inspector">
      <h2>
        {key.list} <span className="ed-id">{f.id}</span>
      </h2>
      {'name' in f && <Text label="Name" value={f.name ?? ''} onChange={(v) => (v === '' && key.list !== 'buildings' && key.list !== 'bridges' && key.list !== 'sectors' && key.list !== 'points' ? unset('name') : set('name', v))} />}
      {key.list === 'areas' && 'kind' in f && <Choice label="Kind" value={f.kind} options={style.areaKinds} onChange={(v) => set('kind', v)} />}
      {key.list === 'lines' && 'kind' in f && <Choice label="Kind" value={f.kind} options={style.lineKinds} onChange={(v) => set('kind', v)} />}
      {key.list === 'points' && 'kind' in f && <Choice label="Kind" value={f.kind} options={['entry', 'rally', 'staging', 'airEntry']} onChange={(v) => set('kind', v)} />}
      {key.list === 'labels' && 'kind' in f && <Choice label="Kind" value={f.kind} options={style.labelKinds} onChange={(v) => set('kind', v)} />}
      {'class' in f && (
        <>
          <Choice label="Class" value={f.class} options={Object.keys(style.roadClasses)} onChange={(v) => set('class', v)} />
          <NumberField label="Lanes" value={f.lanes ?? style.roadClasses[f.class]?.lanes ?? 1} min={1} max={4} onChange={(v) => set('lanes', v)} />
          <Optional label="Width (m)" value={f.width} onChange={(v) => (v === undefined ? unset('width') : set('width', v))} />
          <RoadBridges
            given={f.bridges ?? []}
            built={bridges.filter((b) => b.road === f.id)}
            onChange={(list) => (list.length === 0 ? unset('bridges') : set('bridges', list))}
          />
        </>
      )}
      {'width' in f && key.list === 'lines' && <NumberField label="Width (m)" value={f.width} min={1} onChange={(v) => set('width', v)} />}
      {'height' in f && <NumberField label="Height (m)" value={f.height} min={1} onChange={(v) => set('height', v)} />}
      {'rect' in f && (
        <>
          <Field label="Rectangle">
            {f.rect[0]}, {f.rect[1]} · {f.rect[2]} × {f.rect[3]} m
          </Field>
          <Optional label="Hp" value={f.hp} onChange={(v) => (v === undefined ? unset('hp') : set('hp', v))} />
          {key.list === 'buildings' && (
            <Optional label="Capacity" value={'capacity' in f ? f.capacity : undefined} onChange={(v) => (v === undefined ? unset('capacity') : set('capacity', v))} />
          )}
        </>
      )}
      {'text' in f && <Text label="Text" value={f.text} onChange={(v) => set('text', v)} />}
      {'entry' in f && <Choice label="Entry" value={f.entry} options={entries} onChange={(v) => set('entry', v)} />}
      {'angle' in f && key.list === 'labels' && <NumberField label="Angle (°)" value={f.angle ?? 0} onChange={(v) => set('angle', v)} />}
      {'points' in f && isPathList(key.list) && (
        <label className="ed-check">
          <input type="checkbox" checked={f.smooth ?? false} onChange={(e) => set('smooth', e.target.checked)} /> Smooth
        </label>
      )}
      {'points' in f && <p className="ed-hint">{f.points.length} points. Drag a point to move it, click a segment's middle to add one, Alt-click to make one sharp, Delete to remove it.</p>}
    </section>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="ed-field">
      <span>{label}</span>
      <span>{children}</span>
    </div>
  );
}

function Text({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return (
    <label className="ed-field">
      <span>{label}</span>
      <input type="text" value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

function NumberField({ label, value, min, max, onChange }: { label: string; value: number; min?: number; max?: number; onChange: (v: number) => void }) {
  return (
    <label className="ed-field">
      <span>{label}</span>
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        step="any"
        onChange={(e) => {
          const v = Number(e.target.value);
          if (e.target.value !== '' && Number.isFinite(v)) onChange(v);
        }}
      />
    </label>
  );
}

/** A number that can be left out (the compiler's default then). */
function Optional({ label, value, onChange }: { label: string; value: number | undefined; onChange: (v: number | undefined) => void }) {
  return (
    <label className="ed-field">
      <span>{label}</span>
      <input
        type="number"
        placeholder="default"
        value={value ?? ''}
        step="any"
        onChange={(e) => {
          const v = Number(e.target.value);
          onChange(e.target.value === '' || !Number.isFinite(v) ? undefined : v);
        }}
      />
    </label>
  );
}

function Choice({ label, value, options, onChange }: { label: string; value: string; options: readonly string[]; onChange: (v: string) => void }) {
  const all = options.includes(value) ? options : [value, ...options];
  return (
    <label className="ed-field">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {all.map((o) => (
          <option key={o}>{o}</option>
        ))}
      </select>
    </label>
  );
}
