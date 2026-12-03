import { useRef, useState } from 'react';
import { type Doc, type Feature, type FeatureKey, LISTS, type ListName, sameKey } from '../doc/doc';
import type { Templates } from '../doc/store';
import type { EditorActions } from './actions';

type Props = {
  doc: Doc;
  selection: readonly FeatureKey[];
  hidden: readonly ListName[];
  locked: readonly ListName[];
  templates: Templates;
  actions: EditorActions;
};

const TITLES: Record<ListName, string> = {
  areas: 'Areas',
  hills: 'Hills',
  lines: 'Lines',
  roads: 'Roads',
  buildings: 'Buildings',
  bridges: 'Bridges',
  sectors: 'Sectors',
  points: 'Points',
  approaches: 'Approaches',
  labels: 'Labels',
};

/** A feature's line in the list: its name or text, and what it is. */
function describe(f: Feature): string {
  const name = 'name' in f && f.name ? f.name : 'text' in f ? f.text : '';
  const kind = 'kind' in f ? f.kind : 'class' in f ? f.class : 'entry' in f ? `from ${f.entry}` : 'height' in f ? `${f.height} m` : '';
  return [name, kind].filter(Boolean).join(' · ') || f.id;
}

/** The tracing images, then every list with its features: show or hide a list, lock it,
 * open it, pick a feature, raise or lower the picked area or hill (later ones paint over
 * earlier ones). */
export function Layers({ doc, selection, hidden, locked, templates, actions }: Props) {
  const [open, setOpen] = useState<readonly string[]>(['templates']);
  const toggle = (list: string) => setOpen(open.includes(list) ? open.filter((l) => l !== list) : [...open, list]);
  return (
    <section className="ed-panel ed-layers" aria-label="Layers">
      <h2>Layers</h2>
      <TemplateLayer templates={templates} open={open.includes('templates')} onToggle={() => toggle('templates')} actions={actions} />
      {LISTS.map((list) => {
        const items = doc[list] as Feature[];
        return (
          <div key={list} className="ed-layer">
            <div className="ed-layer-head">
              <button type="button" className="ed-disclose" aria-expanded={open.includes(list)} onClick={() => toggle(list)}>
                {TITLES[list]} <span className="ed-count">{items.length}</span>
              </button>
              <button type="button" className="ed-icon" aria-pressed={!hidden.includes(list)} title="Show" onClick={() => actions.onHidden(list)}>
                {hidden.includes(list) ? 'hidden' : 'shown'}
              </button>
              <button type="button" className="ed-icon" aria-pressed={locked.includes(list)} title="Lock" onClick={() => actions.onLocked(list)}>
                {locked.includes(list) ? 'locked' : 'lock'}
              </button>
            </div>
            {open.includes(list) && (
              <ul>
                {items.map((f) => {
                  const key = { list, id: f.id };
                  const selected = selection.some((k) => sameKey(k, key));
                  return (
                    <li key={f.id} aria-selected={selected}>
                      <button
                        type="button"
                        className="ed-feature"
                        onClick={(e) => actions.onSelect(e.shiftKey ? [...selection, key] : [key])}
                        onDoubleClick={() => actions.onLook({ key })}
                      >
                        <span className="ed-id">{f.id}</span> {describe(f)}
                      </button>
                      {selected && (list === 'areas' || list === 'hills') && (
                        <span className="ed-order">
                          <button type="button" title="Lower" onClick={() => actions.onReorder(key, -1)}>
                            ↓
                          </button>
                          <button type="button" title="Raise" onClick={() => actions.onReorder(key, 1)}>
                            ↑
                          </button>
                        </span>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        );
      })}
    </section>
  );
}

/** The tracing images: add one (or drop it on the map), show, lock, pick, remove. */
function TemplateLayer({ templates, open, onToggle, actions }: { templates: Templates; open: boolean; onToggle: () => void; actions: EditorActions }) {
  const picker = useRef<HTMLInputElement>(null);
  return (
    <div className="ed-layer" aria-label="Templates">
      <div className="ed-layer-head">
        <button type="button" className="ed-disclose" aria-expanded={open} onClick={onToggle}>
          Templates <span className="ed-count">{templates.list.length}</span>
        </button>
        <button type="button" className="ed-icon" onClick={() => picker.current?.click()}>
          Add image…
        </button>
        <input
          ref={picker}
          type="file"
          accept="image/png,image/jpeg,image/webp"
          hidden
          aria-label="Image to trace"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) actions.onAddTemplate(file);
            e.target.value = '';
          }}
        />
      </div>
      {open && (
        <ul>
          {templates.list.map((t) => (
            <li key={t.id} aria-selected={templates.selected === t.id}>
              <button type="button" className="ed-feature" onClick={() => actions.onSelectTemplate(t.id)}>
                <span className="ed-id">{t.id}</span> {t.file}
              </button>
              <span className="ed-order">
                <button type="button" aria-pressed={t.shown} title="Show" onClick={() => actions.onTemplate(t.id, (x) => ({ ...x, shown: !x.shown }))}>
                  {t.shown ? 'shown' : 'hidden'}
                </button>
                <button type="button" aria-pressed={t.locked} title="Lock" onClick={() => actions.onTemplate(t.id, (x) => ({ ...x, locked: !x.locked }))}>
                  {t.locked ? 'locked' : 'lock'}
                </button>
                <button type="button" title="Remove the image" onClick={() => actions.onRemoveTemplate(t.id)}>
                  ×
                </button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
