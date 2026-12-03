// Wires the map editor together: map files ↔ the document store, the document → the
// compile worker → the store, the store → the canvas and the React panels, and pointer
// and keys → the tools → edits. `?map=<name>` opens that map.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import styleText from '../../../content/map-style.json?raw';
import weapons from '../../../content/weapons.json';
import { decodeTerrain, type Grid } from '../bridge/mapGrid';
import { MapCompileClient } from '../bridge/MapCompileClient';
import { loadMapWasm, type MapSource } from '../bridge/mapSource';
import type { Terrain } from '../bridge/protocol';
import { loadMapFont } from '../render/ground/font';
import { EditorCanvas } from './canvas/EditorCanvas';
import { type Doc, type FeatureKey, type ListName, toDoc } from './doc/doc';
import { featureAt, removeFeatures, reorder, replaceFeature } from './doc/edits';
import { newMap } from './doc/newMap';
import { currentDoc, isDirty, useEditor } from './doc/store';
import { styleInfo, weaponRanges } from './doc/style';
import { listMaps, mapEvents, readMap, writeMap } from './files';
import { attachToolInput } from './toolInput';
import { outline } from './tools/features';
import { mergeSectors } from './tools/sectors';
import type { EditorContext } from './tools/Tool';
import type { EditorActions } from './ui/actions';
import { EditorApp } from './ui/EditorApp';

const STYLE = styleInfo(JSON.parse(styleText));
const RANGES = weaponRanges(weapons);
/** The zoom `look` brings a feature to at least (px per m). */
const LOOK_ZOOM = 3;

export async function start(): Promise<void> {
  const editor = useEditor;
  const host = requireElement('editor-canvas');
  const ui = requireElement('editor-ui');
  const params = new URLSearchParams(window.location.search);
  const [wasm, canvas] = await Promise.all([loadMapWasm(), EditorCanvas.mount(host, () => redraw()), loadMapFont()]);
  const compiler = new MapCompileClient(styleText, (compiled) => editor.getState().setCompiled(compiled));

  /** The latest compile's terrain grid, for the bridge tool. */
  let terrain: { source: unknown; grid: Grid<Terrain>; cell: number } | undefined;
  const terrainAt = (p: [number, number]): Terrain | undefined => {
    const c = editor.getState().compiled;
    if (c?.kind !== 'compiled' || c.result.kind !== 'built') return undefined;
    if (terrain?.source !== c.result) terrain = { source: c.result, grid: decodeTerrain(c.result.map), cell: c.result.map.cellSize };
    const x = Math.floor(p[0] / terrain.cell);
    const y = Math.floor(p[1] / terrain.cell);
    if (x < 0 || y < 0 || x >= terrain.grid.width || y >= terrain.grid.height) return undefined;
    return terrain.grid.cells[y * terrain.grid.width + x];
  };
  const context = (): EditorContext | undefined => {
    const s = editor.getState();
    const doc = currentDoc(s);
    if (!doc) return undefined;
    return { doc, selection: s.selection, vertex: s.vertex, zoom: canvas.zoom, flatten: wasm.flatten, style: STYLE, hidden: s.hidden, locked: s.locked, terrainAt, ranges: RANGES };
  };

  const redraw = () => {
    const s = editor.getState();
    const doc = currentDoc(s);
    const c = s.compiled;
    const built = c?.kind === 'compiled' && c.result.kind === 'built' ? c.result : undefined;
    canvas.setPicture({ view: s.view, drawing: built?.drawing, map: built?.map });
    if (!doc) return;
    canvas.setOverlay({
      doc,
      view: s.view,
      overlays: s.overlays,
      hidden: s.hidden,
      selection: s.selection,
      vertex: s.vertex,
      problems: c?.kind === 'compiled' ? c.result.problems : [],
      sketches: tools.tool().sketches(context() ?? ({} as EditorContext)),
      flatten: wasm.flatten,
    });
  };

  const save = async (): Promise<boolean> => {
    const s = editor.getState();
    const doc = currentDoc(s);
    if (s.file.kind !== 'open' || !doc) return false;
    const text = wasm.format(doc as MapSource);
    try {
      await writeMap(s.file.name, text);
      editor.getState().saved(text, doc);
      editor.getState().setStatus(`Saved ${s.file.name}`);
      return true;
    } catch (e) {
      editor.getState().setStatus(e instanceof Error ? e.message : String(e));
      return false;
    }
  };
  const tools = attachToolInput(canvas.canvas, (p) => canvas.worldAt(p), context, { save: () => void save(), changed: redraw });

  /** Reads a file's text as a document, or says why it can't. */
  const parse = (text: string): Doc | string => {
    try {
      return toDoc(JSON.parse(text) as MapSource);
    } catch (e) {
      return `not JSON: ${e instanceof Error ? e.message : String(e)}`;
    }
  };
  const open = async (name: string) => {
    const s = editor.getState();
    if (isDirty(s) && !window.confirm('Drop the unsaved edits?')) return;
    try {
      const text = await readMap(name);
      const doc = parse(text);
      if (typeof doc === 'string') throw new Error(`${name}: ${doc}`);
      editor.getState().open(name, text, doc);
      canvas.setSize(doc.size);
      editor.getState().setStatus(`Opened ${name}`);
      history.replaceState(null, '', `?map=${encodeURIComponent(name)}`);
    } catch (e) {
      editor.getState().setStatus(e instanceof Error ? e.message : String(e));
    }
  };
  /** Takes text from disk over the document, as one undo step. */
  const takeDisk = (text: string) => {
    const doc = parse(text);
    if (typeof doc === 'string') return editor.getState().setStatus(`The file on disk is ${doc}`);
    const s = editor.getState();
    s.edit(doc);
    s.saved(text, doc);
    canvas.setSize(doc.size);
    s.setStatus('Reloaded from disk');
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

  const actions: EditorActions = {
    onOpen: (name) => void open(name),
    onNew: async (map) => {
      const doc = newMap(map.title, map.width, map.height, map.elevation);
      try {
        await writeMap(map.file, wasm.format(doc as MapSource), true);
        editor.getState().setDialog('none');
        editor.getState().setFiles(await listMaps());
        await open(map.file);
      } catch (e) {
        editor.getState().setStatus(e instanceof Error ? e.message : String(e));
      }
    },
    onSave: () => void save(),
    onReload: () => {
      const f = editor.getState().file;
      if (f.kind === 'open' && f.disk.kind === 'changed') takeDisk(f.disk.text);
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
    onChange: (key, feature) => editDoc((doc) => replaceFeature(doc, key.list, feature as never), 'Change'),
    onMap: (fields) => editDoc((doc) => ({ ...doc, ...fields }), 'Change map'),
    onReorder: (key, by) => editDoc((doc) => reorder(doc, key, by), by > 0 ? 'Raise' : 'Lower'),
    onMerge: () => {
      const [a, b] = editor.getState().selection;
      if (!a || !b) return;
      editDoc((doc) => mergeSectors(doc, a.id, b.id, wasm.flatten), 'Merge sectors');
      editor.getState().select([a]);
    },
    onDelete: () => editDoc((doc) => removeFeatures(doc, editor.getState().selection), 'Delete'),
    onTestPlay: async () => {
      const f = editor.getState().file;
      if (f.kind !== 'open') return;
      if (isDirty(editor.getState()) && !(await save())) return;
      editor.getState().setStatus('Test play opens once the map is built for the game');
      pendingPlay = f.name;
      // A map saved before and built already plays at once.
      if (editor.getState().build.kind === 'done' && !isDirty(editor.getState())) playNow(f.name);
    },
    onDialog: (dialog) => editor.getState().setDialog(dialog),
  };
  let pendingPlay: string | undefined;
  const playNow = (name: string) => {
    pendingPlay = undefined;
    window.open(`./?map=${encodeURIComponent(name)}`, '_blank');
  };

  createRoot(ui).render(createElement(EditorApp, { style: STYLE, actions }));

  // The document changed: compile it (the worker keeps only the newest) and redraw.
  editor.subscribe((s, before) => {
    const doc = currentDoc(s);
    if (doc && doc !== currentDoc(before)) compiler.compile(doc as MapSource);
    redraw();
  });

  mapEvents((event) => {
    const s = editor.getState();
    if (s.file.kind !== 'open' || event.name !== s.file.name) {
      if (event.kind === 'changed') void listMaps().then((files) => editor.getState().setFiles(files));
      return;
    }
    if (event.kind === 'built') {
      s.setBuild({ kind: 'done', ok: event.ok, output: event.output });
      if (pendingPlay === event.name) {
        if (event.ok) playNow(event.name);
        else s.setStatus('The map has errors; fix them to play it');
      }
      return;
    }
    const file = s.file;
    void readMap(event.name).then((text) => {
      if (text === file.saved) return;
      if (isDirty(editor.getState())) editor.getState().setDisk({ kind: 'changed', text });
      else takeDisk(text);
    });
  });

  try {
    const files = await listMaps();
    editor.getState().setFiles(files);
    const wanted = params.get('map');
    const first = wanted && files.includes(wanted) ? wanted : files.includes('river-town') ? 'river-town' : files[0];
    if (first) await open(first);
    else editor.getState().setDialog('new');
  } catch (e) {
    editor.getState().setStatus(e instanceof Error ? e.message : String(e));
  }
  window.addEventListener('beforeunload', (event) => {
    if (isDirty(editor.getState())) event.preventDefault();
  });
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in editor.html`);
  return element;
}
