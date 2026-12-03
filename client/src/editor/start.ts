// Wires the map editor together: map files ↔ the document store, the document → the
// compile worker → the store, the store → the canvas and the React panels, and pointer
// and keys → the tools → edits. `?map=<name>` opens that map; shipped maps never open here.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import styleText from '../../../content/map-style.json?raw';
import movementText from '../../../content/movement.json?raw';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import { MapCompileClient } from '../bridge/MapCompileClient';
import { loadMapWasm, type MapSource } from '../bridge/mapSource';
import { loadMapFont } from '../render/ground/font';
import { EditorCanvas } from './canvas/EditorCanvas';
import { clipboardFeatures, pasteFeatures } from './doc/clipboard';
import type { Doc, FeatureKey, ListName } from './doc/doc';
import { featureAt, removeFeatures, reorder, replaceFeature } from './doc/edits';
import { builtMap, currentDoc, isDirty, useEditor } from './doc/store';
import { styleInfo, weaponRanges } from './doc/style';
import { mapEvents, readMap, templateUrl } from './files';
import { firstMap, mapFile } from './mapFile';
import { missionFiles } from './mission/missionFiles';
import { renamedBy } from './mission/rename';
import { recovery } from './recovery';
import { resizer } from './resize';
import { templateFiles } from './templateFiles';
import { groundViews } from './views';
import { attachToolInput } from './toolInput';
import { outline } from './tools/features';
import { mergeSectors } from './tools/sectors';
import type { EditorContext } from './tools/Tool';
import type { EditorActions } from './ui/actions';
import type { Edges } from './ui/dialogs';
import { EditorApp } from './ui/EditorApp';

const STYLE = styleInfo(JSON.parse(styleText));
const RANGES = weaponRanges(weapons);
/** What the Sight tool offers: each unit's sight, then the weapons' ranges. */
const SIGHTS = [...units.map((u) => ({ name: `${u.name} sight`, range: u.sight })), ...RANGES]
  .filter((r, i, all) => all.findIndex((x) => x.range === r.range) === i)
  .sort((a, b) => a.range - b.range);
/** The zoom `look` brings a feature to at least (px per m). */
const LOOK_ZOOM = 3;

export async function start(): Promise<void> {
  const editor = useEditor;
  const host = requireElement('editor-canvas');
  const ui = requireElement('editor-ui');
  const params = new URLSearchParams(window.location.search);
  const [wasm, canvas] = await Promise.all([
    loadMapWasm(styleText, movementText),
    EditorCanvas.mount(
      host,
      () => redraw(),
      (file, aspect) => templates.loaded(file, aspect),
    ),
    loadMapFont(),
  ]);
  const compiler = new MapCompileClient(styleText, movementText, (compiled) => editor.getState().setCompiled(compiled));
  const views = groundViews(wasm);
  const templates = templateFiles({ viewCentre: () => canvas.viewCentre, maxTexture: canvas.maxTexture });
  const missions = missionFiles(wasm);
  const mirror = recovery({ parse: (text) => files.parse(text), format: (doc) => wasm.format(doc as MapSource) });
  const files = mapFile({
    format: wasm.format,
    sized: (doc) => canvas.setSize(doc.size),
    opened: async (name, text) => {
      await Promise.all([templates.load(name), missions.list(name)]);
      mirror.offer(name, text);
    },
    settled: (name) => mirror.clear(name),
  });

  const resize = resizer({
    wasm,
    missions,
    templates,
    apply: (doc) => tools.apply([{ kind: 'edit', doc, label: 'Resize' }]),
    sized: (doc) => canvas.setSize(doc.size),
  });

  const context = (): EditorContext | undefined => {
    const s = editor.getState();
    const doc = currentDoc(s);
    if (!doc) return undefined;
    return {
      doc,
      selection: s.selection,
      vertex: s.vertex,
      zoom: canvas.zoom,
      flatten: wasm.flatten,
      style: STYLE,
      hidden: s.hidden,
      locked: s.locked,
      proposeBridge: (at) => wasm.proposeBridge(doc as MapSource, at),
      ranges: RANGES,
      templates: s.templates,
      mission: missions.context(),
      sightFrom: views.sightFrom(builtMap(s)?.map),
    };
  };

  const redraw = () => {
    const s = editor.getState();
    const doc = currentDoc(s);
    const built = builtMap(s);
    const missionsMode = s.mode === 'missions';
    canvas.setPicture({ view: missionsMode ? 'preview' : s.view, drawing: built?.drawing, map: built?.map });
    const f = s.file;
    if (f.kind === 'open') canvas.setTemplates({ list: missionsMode ? [] : s.templates.list, url: (file) => templateUrl(f.name, file), view: s.view }, s.templates.aspects);
    if (!doc) return;
    const c = context();
    canvas.setOverlay({
      doc,
      view: missionsMode ? 'preview' : s.view,
      overlays: missionsMode ? [] : s.overlays,
      hidden: missionsMode ? ['areas', 'hills', 'lines', 'roads', 'buildings', 'bridges', 'points', 'approaches', 'labels'] : s.hidden,
      selection: missionsMode ? [] : s.selection,
      vertex: s.vertex,
      problems: s.compiled?.kind === 'compiled' ? s.compiled.result.problems : [],
      sketches: c ? tools.tool().sketches(c) : [],
      flatten: wasm.flatten,
      mission: missionsMode ? missions.picture() : undefined,
      views: missionsMode ? undefined : views.picture(built?.map, s.overlays.includes('routes'), s.overlays.includes('vehicles')),
      bounds: s.dialog === 'resize' && resizing ? [-resizing.left, -resizing.top, doc.size.width + resizing.left + resizing.right, doc.size.height + resizing.top + resizing.bottom] : undefined,
    });
  };

  const tools = attachToolInput(canvas.canvas, (p) => canvas.worldAt(p), context, {
    save: () => void (editor.getState().mode === 'missions' ? missions.save() : files.save()),
    saveAs: () => editor.getState().setDialog('saveAs'),
    help: () => editor.getState().setDialog(editor.getState().dialog === 'help' ? 'none' : 'help'),
    copy: () => {
      const s = editor.getState();
      const doc = currentDoc(s);
      if (!doc || s.selection.length === 0) return;
      const copied = clipboardFeatures(doc, s.selection);
      void navigator.clipboard?.writeText(copied.text).catch(() => undefined);
      clipboard = copied.text;
      s.setStatus(copied.skipped > 0 ? `Copied ${copied.count} (sectors stay)` : `Copied ${copied.count}`);
    },
    paste: (at) => void paste(at),
    changed: () => redraw(),
    templates: (t, save) => templates.set(t, save),
    askDistance: (id, a, b) => templates.askDistance(id, a, b),
  });

  /** What was last copied, for when the system clipboard can't be read. */
  let clipboard = '';
  const paste = async (at: [number, number]) => {
    const doc = currentDoc(editor.getState());
    if (!doc) return;
    const text = (await navigator.clipboard?.readText().catch(() => '')) || clipboard;
    const pasted = pasteFeatures(doc, text, at);
    if (typeof pasted === 'string') return editor.getState().setStatus(pasted);
    tools.apply([{ kind: 'edit', doc: pasted.doc, label: `Pasted ${pasted.keys.length}` }, { kind: 'select', selection: pasted.keys }]);
  };

  const look = (target: { key: FeatureKey } | { at: [number, number] }) => {
    if ('at' in target) return canvas.lookAt(target.at, LOOK_ZOOM);
    const doc = currentDoc(editor.getState());
    const f = doc && featureAt(doc, target.key);
    if (!f) return;
    const line = outline(target.key.list, f, wasm.flatten);
    const xs = line.map((p) => p[0]);
    const ys = line.map((p) => p[1]);
    canvas.lookAt([(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2], LOOK_ZOOM);
  };
  const toggle = <T>(list: readonly T[], item: T) => (list.includes(item) ? list.filter((x) => x !== item) : [...list, item]);
  const editDoc = (change: (doc: Doc) => Doc | string, label: string) => {
    const doc = currentDoc(editor.getState());
    if (!doc) return;
    const next = change(doc);
    if (typeof next === 'string') return editor.getState().setStatus(next);
    tools.apply([{ kind: 'edit', doc: next, label }]);
  };

  let renames = Promise.resolve();
  /** The edges in the Resize dialog, outlined on the map. */
  let resizing: Edges | undefined;
  let pendingPlay: string | undefined;
  const playNow = (url: string) => {
    pendingPlay = undefined;
    window.open(url, '_blank');
  };
  /** Saves (which builds it for the game), waits for the build and opens the game on
   * `url`. */
  const testPlay = async (url: string) => {
    if (editor.getState().file.kind !== 'open') return;
    pendingPlay = url;
    if (!(await files.save())) {
      pendingPlay = undefined;
      return;
    }
    if (pendingPlay !== undefined) editor.getState().setStatus('Test play opens once the map is built for the game');
  };

  const actions: EditorActions = {
    onOpen: (name) => {
      editor.getState().setDialog('none');
      void files.open(name);
    },
    onNew: (map) => void files.create(map),
    onSave: () => void files.save(),
    onSaveAs: (to, withMissions) => void files.saveAs(to, withMissions),
    onDuplicate: (from, to, withMissions) => void files.duplicate(from, to, withMissions),
    onRename: (from, to) => void files.rename(from, to),
    onDeleteMap: (name) => void files.remove(name),
    onReload: () => {
      const f = editor.getState().file;
      if (f.kind === 'open' && f.disk.kind === 'changed') files.takeDisk(f.disk.text);
    },
    onKeepMine: () => editor.getState().setDisk({ kind: 'same' }),
    onUndo: () => editor.getState().undo(),
    onRedo: () => editor.getState().redo(),
    onTool: (tool) => editor.getState().setTool(tool),
    onView: (view) => editor.getState().setView(view),
    onOverlay: (overlay) => editor.getState().setOverlays(toggle(editor.getState().overlays, overlay)),
    onHidden: (list: ListName) => editor.getState().setHidden(toggle(editor.getState().hidden, list)),
    onLocked: (list: ListName) => editor.getState().setLocked(toggle(editor.getState().locked, list)),
    onSelect: (selection) => editor.getState().select(selection),
    onLook: look,
    onChange: (key, feature) => {
      const doc = currentDoc(editor.getState());
      const renamed = renamedBy(key.list, doc && (featureAt(doc, key) as { name?: string; kind?: string } | undefined), feature as { name?: string; kind?: string });
      editDoc((d) => replaceFeature(d, key.list, feature as never), 'Change');
      // The missions follow a renamed sector, entry or bridge, one rename after another.
      if (renamed) renames = renames.then(() => missions.renamed(renamed));
    },
    onMap: (fields) => editDoc((doc) => ({ ...doc, ...fields }), 'Change map'),
    onReorder: (key, by) => editDoc((doc) => reorder(doc, key, by), by > 0 ? 'Raise' : 'Lower'),
    onMerge: () => {
      const [a, b] = editor.getState().selection;
      if (!a || !b) return;
      editDoc((doc) => mergeSectors(doc, a.id, b.id, wasm.flatten), 'Merge sectors');
      editor.getState().select([a]);
    },
    onDelete: () => editDoc((doc) => removeFeatures(doc, editor.getState().selection), 'Delete'),
    onTestPlay: () => {
      const f = editor.getState().file;
      if (f.kind === 'open') void testPlay(`./?map=${encodeURIComponent(f.name)}`);
    },
    onDialog: (dialog) => editor.getState().setDialog(dialog),
    onAddTemplate: (file) => void templates.add(file),
    onTemplate: (id, change) => templates.change(id, change, 'Template'),
    onSelectTemplate: (id) => {
      const s = editor.getState();
      s.setTemplates({ ...s.templates, selected: id });
      if (id !== undefined) s.setTool({ kind: 'template', step: 'arrange' });
    },
    onRemoveTemplate: (id) => void templates.remove(id),
    onTwoPointScale: () => editor.getState().setTool({ kind: 'template', step: 'twoPoints' }),
    onRestore: () => mirror.restore(),
    onDiscard: () => mirror.discard(),
    onResize: (edges) => void resize(edges),
    ...missions.actions({
      testPlay: (url) => void testPlay(url),
    }),
  };

  createRoot(ui).render(
    createElement(EditorApp, {
      style: STYLE,
      ranges: SIGHTS,
      actions,
      onResizeEdges: (edges) => {
        resizing = edges;
        redraw();
      },
    }),
  );

  // The document changed: compile it (the worker keeps only the newest), mirror it for
  // crash safety, and redraw.
  editor.subscribe((s, before) => {
    const doc = currentDoc(s);
    if (doc && doc !== currentDoc(before)) {
      compiler.compile(doc as MapSource);
      mirror.changed();
    }
    if (s.compiled !== before.compiled || s.missionHistory !== before.missionHistory) missions.changed(s.compiled !== before.compiled);
    redraw();
  });

  mapEvents((event) => {
    const s = editor.getState();
    if (event.kind === 'missionChanged') return missions.diskChanged(event.map, event.id);
    if (s.file.kind !== 'open' || event.name !== s.file.name) {
      if (event.kind === 'changed') void files.refresh();
      return;
    }
    if (event.kind === 'built') {
      s.setBuild({ kind: 'done', ok: event.ok, output: event.output });
      if (pendingPlay !== undefined) {
        if (event.ok) playNow(pendingPlay);
        else s.setStatus('The map has errors; fix them to play it');
      }
      return;
    }
    const file = s.file;
    readMap(event.name)
      .then((text) => {
        if (text === file.saved) return;
        if (isDirty(editor.getState())) editor.getState().setDisk({ kind: 'changed', text });
        else files.takeDisk(text);
      })
      // Gone (renamed or deleted, here or elsewhere): the list says so.
      .catch(() => void files.refresh());
  });

  // Drop an image on the canvas to trace it.
  host.addEventListener('dragover', (event) => event.preventDefault());
  host.addEventListener('drop', (event) => {
    event.preventDefault();
    const file = [...(event.dataTransfer?.files ?? [])].find((f) => f.type.startsWith('image/'));
    if (file && editor.getState().mode === 'map') void templates.add(file);
  });

  try {
    await files.refresh();
    const first = firstMap(editor.getState().files, params.get('map'));
    if (first) await files.open(first);
    else editor.getState().setDialog('new');
  } catch (e) {
    editor.getState().setStatus(e instanceof Error ? e.message : String(e));
  }
  window.addEventListener('beforeunload', (event) => {
    if (isDirty(editor.getState()) || missions.dirty()) event.preventDefault();
  });
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in editor.html`);
  return element;
}
