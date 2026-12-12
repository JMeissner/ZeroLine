// The editor's state: the open map and its history, the selection, the chosen tool and view,
// the latest compile, the map's tracing images, and in Missions mode the open mission and
// its history. Data and setters only; the edits are made by tools and `editor/start.ts`
// (code rule 6).
import { create } from 'zustand';
import type { Compiled } from '../../bridge/MapCompileClient';
import type { MissionProblem } from '../../bridge/mapSource';
import type { MapPoint } from '../../bridge/mapSource';
import type { MissionSetup } from '../../bridge/protocol';
import type { MapEntry, MissionEntry } from './entries';
import type { Doc, FeatureKey, ListName } from './doc';
import { type History, redo, record, startHistory, undo } from './history';
import type { Template } from './templates';

/** The file being edited. `saved` is the text last read from or written to disk. */
export type OpenFile =
  | { kind: 'none' }
  | { kind: 'open'; name: string; saved: string; savedDoc: Doc; disk: DiskState };

/** What's on disk compared with what was last loaded or saved. */
export type DiskState = { kind: 'same' } | { kind: 'changed'; text: string };

export type View = 'edit' | 'grid' | 'preview';
/** Drawn over any view. Sectors are a layer (shown or hidden in the layers list). */
export type Overlay = 'ids' | 'grid' | 'problems' | 'routes' | 'vehicles';
/** The map's own work, or its missions (the map read-only, in the game's look). */
export type Mode = 'map' | 'missions';
export type Dialog = 'none' | 'new' | 'open' | 'saveAs' | 'resize' | 'help';

/** The drawing tools, and what each draws. */
export type ToolChoice =
  | { kind: 'select' }
  | { kind: 'road'; roadClass: string }
  | { kind: 'area'; areaKind: string }
  | { kind: 'hill' }
  | { kind: 'line'; lineKind: string }
  | { kind: 'building' }
  | { kind: 'bridge' }
  | { kind: 'point'; pointKind: MapPoint['kind'] }
  | { kind: 'split' }
  | { kind: 'approach' }
  | { kind: 'label' }
  | { kind: 'measure' }
  | { kind: 'template'; step: 'arrange' | 'twoPoints' }
  | { kind: 'sight'; range: number };

/** The mission tools: what a click on the map changes in the open mission. */
export type MissionToolChoice =
  | { kind: 'territory' }
  | { kind: 'deploy' }
  | { kind: 'keep' }
  | { kind: 'demolish' }
  | { kind: 'home'; side: 'defender' | 'attacker' }
  | { kind: 'commandPost' };

/** The last `harness map build` of the open file (dev server only). */
export type Build = { kind: 'none' } | { kind: 'done'; ok: boolean; output: string };

/** A point of a path feature that's picked: Delete removes it, C makes it sharp. */
export type Vertex = { key: FeatureKey; index: number };

/** The map's tracing images (`maps-src/templates/<map>/`): not in the document or its undo.
 * `aspects` are the loaded images' height / width, by file. */
export type Templates = { list: readonly Template[]; selected: string | undefined; aspects: Readonly<Record<string, number>> };

/** The open mission, as its file was last loaded or saved. */
export type MissionFile =
  | { kind: 'none' }
  | { kind: 'open'; id: string; saved: string; savedDoc: MissionSetup; disk: MissionDisk };
export type MissionDisk = { kind: 'same' } | { kind: 'changed'; text: string };

/** Unsaved edits a closed tab left behind (crash safety), offered back when the file opens. */
export type Recovery =
  | { kind: 'none' }
  | { kind: 'offered'; what: 'map' | 'mission'; at: number; text: string; diskChanged: boolean };

export type EditorState = {
  files: readonly MapEntry[];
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
  dialog: Dialog;
  templates: Templates;
  mode: Mode;
  missions: readonly MissionEntry[];
  mission: MissionFile;
  missionHistory: History<MissionSetup> | undefined;
  missionTool: MissionToolChoice;
  /** The open mission's problems, checked after each edit and compile. */
  missionProblems: readonly MissionProblem[];
  /** Every mission of the map against its latest compile, for the map's Problems panel. */
  mapMissionProblems: Readonly<Record<string, readonly MissionProblem[]>>;
  recovery: Recovery;
  /** The active tool's one-line hint, for the status bar. */
  hint: string;

  setFiles(files: readonly MapEntry[]): void;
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
  setDialog(dialog: Dialog): void;
  setTemplates(templates: Templates): void;
  setMode(mode: Mode): void;
  setMissions(missions: readonly MissionEntry[]): void;
  openMission(id: string, text: string, doc: MissionSetup): void;
  closeMission(): void;
  savedMission(text: string, doc: MissionSetup): void;
  setMissionDisk(disk: MissionDisk): void;
  editMission(doc: MissionSetup, group?: string): void;
  setMissionTool(tool: MissionToolChoice): void;
  setMissionProblems(problems: readonly MissionProblem[]): void;
  setMapMissionProblems(problems: Readonly<Record<string, readonly MissionProblem[]>>): void;
  setRecovery(recovery: Recovery): void;
  setHint(hint: string): void;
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
  templates: { list: [], selected: undefined, aspects: {} },
  mode: 'map',
  missions: [],
  mission: { kind: 'none' },
  missionHistory: undefined,
  missionTool: { kind: 'territory' },
  missionProblems: [],
  mapMissionProblems: {},
  recovery: { kind: 'none' },
  hint: '',

  setFiles: (files) => set({ files }),
  open: (name, text, doc) =>
    set({
      file: { kind: 'open', name, saved: text, savedDoc: doc, disk: { kind: 'same' } },
      history: startHistory(doc),
      selection: [],
      vertex: undefined,
      compiled: undefined,
      build: { kind: 'none' },
      templates: { list: [], selected: undefined, aspects: {} },
      missions: [],
      mission: { kind: 'none' },
      missionHistory: undefined,
      missionProblems: [],
      mapMissionProblems: {},
      recovery: { kind: 'none' },
    }),
  saved: (text, doc) =>
    set((s) => (s.file.kind === 'open' ? { file: { ...s.file, saved: text, savedDoc: doc, disk: { kind: 'same' } } } : {})),
  setDisk: (disk) => set((s) => (s.file.kind === 'open' ? { file: { ...s.file, disk } } : {})),
  edit: (doc, group) => set((s) => (s.history ? { history: record(s.history, doc, group) } : {})),
  undo: () =>
    set((s) =>
      s.mode === 'missions' ? (s.missionHistory ? { missionHistory: undo(s.missionHistory) } : {}) : s.history ? { history: undo(s.history), vertex: undefined } : {},
    ),
  redo: () =>
    set((s) =>
      s.mode === 'missions' ? (s.missionHistory ? { missionHistory: redo(s.missionHistory) } : {}) : s.history ? { history: redo(s.history), vertex: undefined } : {},
    ),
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
  setTemplates: (templates) => set({ templates }),
  setMode: (mode) => set({ mode, selection: [], vertex: undefined }),
  setMissions: (missions) => set({ missions }),
  openMission: (id, text, doc) =>
    set({ mission: { kind: 'open', id, saved: text, savedDoc: doc, disk: { kind: 'same' } }, missionHistory: startHistory(doc), missionProblems: [], recovery: { kind: 'none' } }),
  closeMission: () => set({ mission: { kind: 'none' }, missionHistory: undefined, missionProblems: [] }),
  savedMission: (text, doc) =>
    set((s) => (s.mission.kind === 'open' ? { mission: { ...s.mission, saved: text, savedDoc: doc, disk: { kind: 'same' } } } : {})),
  setMissionDisk: (disk) => set((s) => (s.mission.kind === 'open' ? { mission: { ...s.mission, disk } } : {})),
  editMission: (doc, group) => set((s) => (s.missionHistory ? { missionHistory: record(s.missionHistory, doc, group) } : {})),
  setMissionTool: (missionTool) => set({ missionTool }),
  setMissionProblems: (missionProblems) => set({ missionProblems }),
  setMapMissionProblems: (mapMissionProblems) => set({ mapMissionProblems }),
  setRecovery: (recovery) => set({ recovery }),
  setHint: (hint) => set({ hint }),
}));

/** The document being edited. */
export function currentDoc(state: Pick<EditorState, 'history'>): Doc | undefined {
  return state.history?.present;
}

/** The mission being edited. */
export function currentMission(state: Pick<EditorState, 'missionHistory'>): MissionSetup | undefined {
  return state.missionHistory?.present;
}

/** Whether the document differs from the file as last loaded or saved. */
export function isDirty(state: Pick<EditorState, 'history' | 'file'>): boolean {
  return state.file.kind === 'open' && state.history !== undefined && state.history.present !== state.file.savedDoc;
}

/** Whether the open mission differs from its file. */
export function isMissionDirty(state: Pick<EditorState, 'missionHistory' | 'mission'>): boolean {
  return state.mission.kind === 'open' && state.missionHistory !== undefined && state.missionHistory.present !== state.mission.savedDoc;
}

/** The latest compile's result, if it built. */
export function builtMap(state: Pick<EditorState, 'compiled'>) {
  const c = state.compiled;
  return c?.kind === 'compiled' && c.result.kind === 'built' ? c.result : undefined;
}
