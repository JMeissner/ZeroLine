// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import { DEFAULT_VIEW, type Speed, type View } from '../bridge/protocol';
import { type IntelView, type Phase, QUIET, type SquadStatus } from '../bridge/snapshot';

export type SimView =
  | { kind: 'loading' }
  | {
      kind: 'running';
      /** The map the sim accepted. */
      mapName: string;
      tick: number;
      /** Living agents of both sides (not only the visible ones). */
      agentCount: number;
      /** The speed the worker reports it runs at (not the last button pressed). */
      speed: Speed;
      stepMs: number;
    }
  | { kind: 'failed'; message: string };

/** The active tool. `select` is the default, when nothing else is picked. */
export type ToolState =
  | { kind: 'select' }
  | { kind: 'deploy'; unit: number }
  | { kind: 'build'; structure: number; turned: boolean }
  | { kind: 'demolish' }
  | { kind: 'ability'; ability: number };
/** What the panels can pick: a palette item, or a debug tool. Picking the active one again
 * puts it away. */
export type ToolChoice =
  | { kind: 'deploy'; unit: number }
  | { kind: 'build'; structure: number }
  | { kind: 'demolish' }
  | { kind: 'ability'; ability: number };

/** A mission's id: its key in `app/start.ts`'s list (`river-town`). */
export type MissionId = string;

/** Which screen is up (plan M10, Decision 11). Set only by `app/flow.ts`. The battle is prep
 * or the assault, as the snapshot says. */
export type Screen =
  | { kind: 'loading' }
  | { kind: 'missions' }
  | { kind: 'briefing'; mission: MissionId }
  | { kind: 'battle'; mission: MissionId }
  | { kind: 'debrief'; mission: MissionId };

/** A mission in the list. */
export type MissionCard = { id: MissionId; name: string; objective: string };

/** The briefing, as text (`app/briefingText.ts`). */
export type BriefingView = {
  name: string;
  text: string;
  /** The objective in one line. */
  objective: string;
  /** `Steamroller · 4 waves`. */
  enemy: string;
  budget: number;
  /** The player's abilities, by name. */
  abilities: string[];
};

/** A bridge with work on it, as the objective panel shows it. */
export type BridgeCharge = {
  /** Index into the map's destructibles. */
  bridge: number;
  name: string;
  /** 0–1. */
  progress: number;
  state: 'wiring' | 'wired' | 'down';
};

/** The objective and its clock, in the assault. */
export type ObjectiveView = {
  /** `Hold West road and Church hill`. */
  text: string;
  /** Game seconds left on its clock; undefined when none runs. */
  secondsLeft: number | undefined;
  charges: BridgeCharge[];
};

/** The debrief, as text (`app/debriefText.ts`). */
export type DebriefView = {
  outcome: 'won' | 'lost';
  /** `Lost: Church hill fell at 7:40` / `Won: held until 10:00 · Gold`. */
  title: string;
  /** How it went: the breach, and every loss after it. */
  story: string[];
  /** A win's score: one line per term, and the total. */
  card: { label: string; points: number }[] | undefined;
  total: number | undefined;
};

/** Something for sale: an index into the catalog's units or structures. */
export type PaletteItem = { index: number; name: string; cost: number };

/** The mission's state, as the HUD shows it. */
export type MissionView = {
  phase: Phase;
  /** The budget left (the viewer's). */
  budget: number;
  /** The budget at the start of prep. */
  total: number;
  units: PaletteItem[];
  structures: PaletteItem[];
  /** Game seconds since the assault started (0 in prep). */
  assaultSeconds: number;
  /** The viewer's zones. */
  zones: number;
  /** The attacker's momentum, 0–1. */
  momentum: number;
  waves: WavesInfo;
};

/** The attack's waves, as the assault bar shows them. */
export type WavesInfo = {
  arrived: number;
  total: number;
  /** Game seconds to the next wave at the current momentum; undefined when none is coming. */
  nextSeconds: number | undefined;
};

export type SquadCounts = { total: number } & Record<SquadStatus, number>;

/** What's selected, as the panels describe it. */
export type SelectionView =
  | SquadSelection
  | { kind: 'zone'; squads: number }
  | { kind: 'structure'; name: string };

/** A selected squad. */
export type SquadSelection = {
  kind: 'squad';
  unit: string;
  side: 'attacker' | 'defender';
  status: SquadStatus;
  alive: number;
  size: number;
  /** Whether it's the viewer's own (else its morale isn't known). */
  own: boolean;
  /** 0–1 (0 for an enemy squad: not known). */
  morale: number;
  /** Mean, 0–1. */
  suppression: number;
};

/** The viewer's command points, as the ability bar shows them. */
export type CommandInfo = {
  points: number;
  max: number;
  /** Toward the next point, 0–1. */
  progress: number;
};

/** One button of the ability bar, in the mission's order (hotkey: its position + 1). */
export type AbilityItem = {
  /** Index into the catalog's abilities. */
  index: number;
  name: string;
  /** Command points. */
  cost: number;
  /** Game seconds until it's ready (0: now). */
  readySeconds: number;
};

export const NO_COMMAND_POINTS: CommandInfo = { points: 0, max: 0, progress: 0 };

/** One of the enemy commander's radio reports, as the radio line shows it. */
export type RadioReport = {
  /** Counts up with every report, so the newest can be told apart. */
  id: number;
  /** Game seconds of the assault when it came. */
  at: number;
  text: string;
};

/** How many reports the radio line keeps. */
export const RADIO_LENGTH = 3;

/** Per side: defender, attacker. */
export type PerSide = readonly [number, number];

/** The fighting, as the panel shows it. */
export type BattleView = {
  /** Agents in the snapshot (for the enemy: only the ones the view sees). */
  seen: PerSide;
  /** Killed so far. */
  killed: PerSide;
  /** Shots in the last game second. */
  shotsPerSecond: number;
};

export type ViewModel = {
  screen: Screen;
  missions: MissionCard[];
  briefing: BriefingView | undefined;
  /** In a mission with an objective, once the sim is running. */
  objective: ObjectiveView | undefined;
  /** After the battle was decided. */
  debrief: DebriefView | undefined;
  sim: SimView;
  /** Battlefield frames per second, sampled a few times a second. */
  fps: number;
  /** The camera's zoom relative to the fitted view (1 = the whole map). */
  zoom: number;
  /** Whose picture the battlefield shows (asked of the worker). */
  view: View;
  tool: ToolState;
  selection: SelectionView | undefined;
  squads: SquadCounts;
  battle: BattleView;
  /** The latest presentation events as text, oldest first. */
  events: string[];
  /** Known once the sim is running. */
  mission: MissionView | undefined;
  /** Why the player's last command was refused, for a few seconds. */
  notice: string | undefined;
  /** A sector changing hands or a wave arriving (`North crossing lost`), for a few
   * seconds. */
  news: string | undefined;
  /** The enemy commander's plan, as its reports tell it (from the snapshot). */
  intel: IntelView;
  /** Its last reports and the enemy's strikes, newest first (at most `RADIO_LENGTH`). */
  radio: RadioReport[];
  /** The viewer's command points. */
  command: CommandInfo;
  /** The viewer's abilities, in the mission's order. */
  abilities: AbilityItem[];
  setScreen: (screen: Screen) => void;
  setMissions: (missions: MissionCard[]) => void;
  setBriefing: (briefing: BriefingView | undefined) => void;
  setObjective: (objective: ObjectiveView | undefined) => void;
  setDebrief: (debrief: DebriefView | undefined) => void;
  setSim: (sim: SimView) => void;
  setFps: (fps: number) => void;
  setZoom: (zoom: number) => void;
  setView: (view: View) => void;
  setTool: (tool: ToolState) => void;
  setSelection: (selection: SelectionView | undefined) => void;
  setSquads: (squads: SquadCounts) => void;
  setBattle: (battle: BattleView) => void;
  setEvents: (events: string[]) => void;
  setMission: (mission: MissionView) => void;
  setNotice: (notice: string | undefined) => void;
  setNews: (news: string | undefined) => void;
  setIntel: (intel: IntelView) => void;
  setRadio: (radio: RadioReport[]) => void;
  setCommand: (command: CommandInfo) => void;
  setAbilities: (abilities: AbilityItem[]) => void;
};

export const NO_SQUADS: SquadCounts = {
  total: 0,
  holding: 0,
  moving: 0,
  arrived: 0,
  noRoute: 0,
  inContact: 0,
  assaulting: 0,
  fallingBack: 0,
  routed: 0,
  garrisoned: 0,
  pinned: 0,
  unknown: 0,
};
export const NO_BATTLE: BattleView = { seen: [0, 0], killed: [0, 0], shotsPerSecond: 0 };

export const useViewModel = create<ViewModel>()((set) => ({
  screen: { kind: 'loading' },
  missions: [],
  briefing: undefined,
  objective: undefined,
  debrief: undefined,
  sim: { kind: 'loading' },
  fps: 0,
  zoom: 1,
  view: DEFAULT_VIEW,
  tool: { kind: 'select' },
  selection: undefined,
  squads: NO_SQUADS,
  battle: NO_BATTLE,
  events: [],
  mission: undefined,
  notice: undefined,
  news: undefined,
  intel: QUIET,
  radio: [],
  command: NO_COMMAND_POINTS,
  abilities: [],
  setScreen: (screen) => set({ screen }),
  setMissions: (missions) => set({ missions }),
  setBriefing: (briefing) => set({ briefing }),
  setObjective: (objective) => set({ objective }),
  setDebrief: (debrief) => set({ debrief }),
  setSim: (sim) => set({ sim }),
  setFps: (fps) => set({ fps }),
  setZoom: (zoom) => set({ zoom }),
  setView: (view) => set({ view }),
  setTool: (tool) => set({ tool }),
  setSelection: (selection) => set({ selection }),
  setSquads: (squads) => set({ squads }),
  setBattle: (battle) => set({ battle }),
  setEvents: (events) => set({ events }),
  setMission: (mission) => set({ mission }),
  setNotice: (notice) => set({ notice }),
  setNews: (news) => set({ news }),
  setIntel: (intel) => set({ intel }),
  setRadio: (radio) => set({ radio }),
  setCommand: (command) => set({ command }),
  setAbilities: (abilities) => set({ abilities }),
}));
