// The open map's file: open, save, take the disk's text, new, Save as, duplicate, rename and
// delete. Shipped maps never reach here: the server hides them and refuses their names.
import shippedJson from '../../../content/shipped.json';
import type { MapSource } from '../bridge/mapSource';
import { type Doc, toDoc } from './doc/doc';
import { newMap, titleOf } from './doc/newMap';
import { currentDoc, isDirty, useEditor } from './doc/store';
import { copyMap, deleteMap, listMaps, type MapEntry, readMap, renameMap, writeMap } from './files';
import type { NewMap } from './ui/actions';

/** The maps that ship with the game: the editor never opens or makes one of these names. */
export const SHIPPED: readonly string[] = shippedJson.maps;

export type MapFileDeps = {
  format: (source: MapSource) => string;
  /** The map's size changed (the camera fits it). */
  sized: (doc: Doc) => void;
  /** A map was opened: load what belongs to it (templates, missions, unsaved edits). */
  opened: (name: string, text: string) => Promise<void>;
  /** Its unsaved edits were saved or dropped. */
  settled: (name: string) => void;
};

/** The map to open first: `wanted` if it's there, else the one changed last. */
export function firstMap(files: readonly MapEntry[], wanted: string | null): string | undefined {
  if (wanted && files.some((f) => f.name === wanted)) return wanted;
  return [...files].sort((a, b) => b.modified - a.modified)[0]?.name;
}

/** Why `name` can't be a new map's file name, or `undefined`. */
export function nameProblem(name: string, files: readonly MapEntry[]): string | undefined {
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(name)) return 'lowercase words joined by -';
  if (SHIPPED.includes(name)) return 'that map ships with the game';
  if (files.some((f) => f.name === name)) return 'a map with this name exists';
  return undefined;
}

export function mapFile(deps: MapFileDeps) {
  const editor = useEditor;
  const status = (e: unknown) => editor.getState().setStatus(e instanceof Error ? e.message : String(e));
  const refresh = async () => editor.getState().setFiles(await listMaps());

  /** Reads a file's text as a document, or says why it can't. */
  const parse = (text: string): Doc | string => {
    try {
      return toDoc(JSON.parse(text) as MapSource);
    } catch (e) {
      return `not JSON: ${e instanceof Error ? e.message : String(e)}`;
    }
  };

  const open = async (name: string, ask = true): Promise<boolean> => {
    if (ask && isDirty(editor.getState()) && !window.confirm('Drop the unsaved edits?')) return false;
    const before = editor.getState().file;
    try {
      const text = await readMap(name);
      const doc = parse(text);
      if (typeof doc === 'string') throw new Error(`${name}: ${doc}`);
      if (before.kind === 'open') deps.settled(before.name);
      editor.getState().open(name, text, doc);
      editor.getState().setMode('map');
      deps.sized(doc);
      editor.getState().setStatus(`Opened ${name}`);
      history.replaceState(null, '', `?map=${encodeURIComponent(name)}`);
      await deps.opened(name, text);
      return true;
    } catch (e) {
      status(e);
      return false;
    }
  };

  const save = async (): Promise<boolean> => {
    const s = editor.getState();
    const doc = currentDoc(s);
    if (s.file.kind !== 'open' || !doc) return false;
    const text = deps.format(doc as MapSource);
    try {
      // The build this save starts is the one Test play waits for.
      editor.getState().setBuild({ kind: 'none' });
      await writeMap(s.file.name, text);
      editor.getState().saved(text, doc);
      editor.getState().setStatus(`Saved ${s.file.name}`);
      deps.settled(s.file.name);
      return true;
    } catch (e) {
      status(e);
      return false;
    }
  };

  /** Takes text from disk over the document, as one undo step. */
  const takeDisk = (text: string) => {
    const doc = parse(text);
    if (typeof doc === 'string') return editor.getState().setStatus(`The file on disk is ${doc}`);
    const s = editor.getState();
    s.edit(doc);
    s.saved(text, doc);
    deps.sized(doc);
    s.setStatus('Reloaded from disk');
  };

  return {
    open,
    save,
    takeDisk,
    parse,
    async create(map: NewMap) {
      const doc = newMap(map.title, map.width, map.height, map.elevation);
      try {
        await writeMap(map.file, deps.format(doc as MapSource), true);
        editor.getState().setDialog('none');
        await refresh();
        await open(map.file);
      } catch (e) {
        status(e);
      }
    },
    /** A copy of the open map called `to`, with its edits (they stay out of the original),
     * opened. */
    async saveAs(to: string, missions: boolean) {
      const s = editor.getState();
      const doc = currentDoc(s);
      if (s.file.kind !== 'open' || !doc) return;
      try {
        await copyMap(s.file.name, to, missions);
        if (isDirty(s)) await writeMap(to, deps.format({ ...doc, name: titleOf(to) } as MapSource));
        deps.settled(s.file.name);
        editor.getState().setDialog('none');
        await refresh();
        await open(to, false);
        editor.getState().setStatus(`Saved as ${to}`);
      } catch (e) {
        status(e);
      }
    },
    async duplicate(from: string, to: string, missions: boolean) {
      try {
        await copyMap(from, to, missions);
        await refresh();
        editor.getState().setStatus(`Copied ${from} to ${to}`);
      } catch (e) {
        status(e);
      }
    },
    async rename(from: string, to: string) {
      const s = editor.getState();
      const isOpen = s.file.kind === 'open' && s.file.name === from;
      if (isOpen && isDirty(s) && !(await save())) return;
      try {
        await renameMap(from, to);
        deps.settled(from);
        await refresh();
        if (isOpen) await open(to, false);
        editor.getState().setStatus(`Renamed ${from} to ${to}`);
      } catch (e) {
        status(e);
      }
    },
    async remove(name: string) {
      try {
        await deleteMap(name);
        deps.settled(name);
        await refresh();
        const s = editor.getState();
        if (s.file.kind === 'open' && s.file.name === name) {
          const next = firstMap(s.files, null);
          if (next) await open(next, false);
          else editor.getState().setDialog('new');
        }
        editor.getState().setStatus(`Deleted ${name}`);
      } catch (e) {
        status(e);
      }
    },
    refresh,
  };
}

export type MapFile = ReturnType<typeof mapFile>;
