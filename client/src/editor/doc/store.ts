// The editor's state: the open file and its history, the selection, the chosen tool and
// view, and the latest compile. Data and setters only; the edits are made by tools and
// `editor/start.ts` (code rule 6).
import { create } from 'zustand';
import type { Compiled } from '../../bridge/MapCompileClient';
import type { Doc, FeatureKey, ListName } from './doc';
import { type History, redo, record, startHistory, undo } from './history';

/** The file being edited. `saved` is the text last read from or written to disk. */
export type OpenFile =
  | { kind: 'none' }
  | { kind: 'open'; name: string; saved: string; savedDoc: Doc; disk: DiskState };

/** What's on disk compared with what was last loaded or saved. */
export type DiskState = { kind: 'same' } | { kind: 'changed'; text: string };

export type View = 'edit' | 'grid' | 'preview';
/** Drawn over any view. Sectors are a layer (shown or hidden in the layers list). */
export type Overlay = 'ids' | 'grid' | 'problems';

/** The drawing tools, and what each draws. */
export type ToolChoice =
  | { kind: 'select' }
  | { kind: 'road'; roadClass: string }
  | { kind: 'area'; areaKind: string }
  | { kind: 'hill' }
  | { kind: 'line'; lineKind: string }
  | { kind: 'building' }
  | { kind: 'bridge' }
  | { kind: 'point'; pointKind: 'entry' | 'rally' | 'staging' }
  | { kind: 'split' }
  | { kind: 'approach' }
  | { kind: 'label' }
  | { kind: 'measure' };

/** The last `harness map build` of the open file (dev server only). */
export type Build = { kind: 'none' } | { kind: 'done'; ok: boolean; output: string };

/** A point of a path feature that's picked: Delete removes it, C makes it sharp. */
export type Vertex = { key: FeatureKey; index: number };

export type EditorState = {
  files: readonly string[];
  file: OpenFile;
  history: History | undefined;
  selection: readonly FeatureKey[];
  vertex: Vertex | undefined;
  tool: ToolChoice;
  view: View;
  overlays: readonly Overlay[];
  hidden: readonly ListName[];
  locked: readonly ListName[];
  compiled: Compiled | undefined;
  build: Build;
  /** One line about the last thing that happened ("Saved", "Merged 2 sectors"). */
  status: string;
  dialog: 'none' | 'new';

  setFiles(files: readonly string[]): void;
  open(name: string, text: string, doc: Doc): void;
  saved(text: string, doc: Doc): void;
  setDisk(disk: DiskState): void;
  edit(doc: Doc, group?: string): void;
  undo(): void;
  redo(): void;
  select(selection: readonly FeatureKey[]): void;
  setVertex(vertex: Vertex | undefined): void;
  setTool(tool: ToolChoice): void;
  setView(view: View): void;
  setOverlays(overlays: readonly Overlay[]): void;
  setHidden(hidden: readonly ListName[]): void;
  setLocked(locked: readonly ListName[]): void;
  setCompiled(compiled: Compiled): void;
  setBuild(build: Build): void;
  setStatus(status: string): void;
  setDialog(dialog: 'none' | 'new'): void;
};

export const useEditor = create<EditorState>((set) => ({
  files: [],
  file: { kind: 'none' },
  history: undefined,
  selection: [],
  vertex: undefined,
  tool: { kind: 'select' },
  view: 'edit',
  overlays: ['problems'],
  hidden: [],
  locked: [],
  compiled: undefined,
  build: { kind: 'none' },
  status: '',
  dialog: 'none',

  setFiles: (files) => set({ files }),
  open: (name, text, doc) =>
    set({
      file: { kind: 'open', name, saved: text, savedDoc: doc, disk: { kind: 'same' } },
      history: startHistory(doc),
      selection: [],
      vertex: undefined,
      compiled: undefined,
      build: { kind: 'none' },
    }),
  saved: (text, doc) =>
    set((s) => (s.file.kind === 'open' ? { file: { ...s.file, saved: text, savedDoc: doc, disk: { kind: 'same' } } } : {})),
  setDisk: (disk) => set((s) => (s.file.kind === 'open' ? { file: { ...s.file, disk } } : {})),
  edit: (doc, group) => set((s) => (s.history ? { history: record(s.history, doc, group) } : {})),
  undo: () => set((s) => (s.history ? { history: undo(s.history), vertex: undefined } : {})),
  redo: () => set((s) => (s.history ? { history: redo(s.history), vertex: undefined } : {})),
  select: (selection) => set({ selection, vertex: undefined }),
  setVertex: (vertex) => set({ vertex }),
  setTool: (tool) => set({ tool }),
  setView: (view) => set({ view }),
  setOverlays: (overlays) => set({ overlays }),
  setHidden: (hidden) => set({ hidden }),
  setLocked: (locked) => set({ locked }),
  setCompiled: (compiled) => set({ compiled }),
  setBuild: (build) => set({ build }),
  setStatus: (status) => set({ status }),
  setDialog: (dialog) => set({ dialog }),
}));

/** The document being edited. */
export function currentDoc(state: Pick<EditorState, 'history'>): Doc | undefined {
  return state.history?.present;
}

/** Whether the document differs from the file as last loaded or saved. */
export function isDirty(state: Pick<EditorState, 'history' | 'file'>): boolean {
  return state.file.kind === 'open' && state.history !== undefined && state.history.present !== state.file.savedDoc;
}
