// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import { type Clock, DEFAULT_VIEW, type View } from '../bridge/protocol';
import { type IntelView, NO_SUPPLIES, type Phase, QUIET, type SquadStatus, type SuppliesView } from '../bridge/snapshot';

export type { Clock } from '../bridge/protocol';

export type SimView =
  | { kind: 'loading' }
  | {
      kind: 'running';
      /** The map the sim accepted. */
      mapName: string;
      tick: number;
      /** Living agents of both sides (not only the visible ones). */
      agentCount: number;
      /** The clock the worker reports (not the last button pressed). */
      clock: Clock;
      stepMs: number;
    }
  | { kind: 'failed'; message: string };

/** The active tool. `select` is the default, when nothing else is picked. */
export type ToolState =
  | { kind: 'select' }
  | { kind: 'deploy'; unit: number }
  /** Buying a squad of `unit` during the assault (plan M24). */
  | { kind: 'recruit'; unit: number }
  | { kind: 'build'; structure: number; turned: boolean; line: LineMeasure | undefined }
  /** Laying a line out for the selected engineers to build (the assault). */
  | { kind: 'construct'; structure: number }
  | { kind: 'demolish' }
  /** `step`: for a lift (plan M22), what the next click picks. */
  | { kind: 'ability'; ability: number; step?: 'squad' | 'spot' | undefined };
/** A line of sandbags or a roadblock being dragged: how long (m) and what it costs. */
export type LineMeasure = { meters: number; cost: number };
/** What the panels can pick: a palette item, or a debug tool. Picking the active one again
 * puts it away. */
export type ToolChoice =
  | { kind: 'deploy'; unit: number }
  | { kind: 'recruit'; unit: number }
  | { kind: 'build'; structure: number }
  /** For the selected squad of engineers, in the assault. */
  | { kind: 'construct'; structure: number }
  | { kind: 'demolish' }
  | { kind: 'ability'; ability: number };

import type {
  BestMedals,
  BriefingView,
  DebriefView,
  FrameView,
  Holder,
  MapPicture,
  MissionCard,
  MissionId,
  ObjectiveView,
  Settings,
  TitleView,
  TutorialProgress,
  TutorialView,
  WorldRect,
  YourMap,
} from './views';
import { DEFAULT_SETTINGS, NO_FRAME_VIEW } from './views';

export type {
  BestMedals,
  BreakView,
  BridgeCharge,
  BriefingView,
  DebriefView,
  FrameView,
  Holder,
  MapPicture,
  MissionCard,
  MissionId,
  ObjectiveView,
  ScreenRect,
  Settings,
  TimelineMark,
  TitleView,
  TutorialCard,
  TutorialProgress,
  TutorialView,
  WorldRect,
  YourMap,
} from './views';
export { DEFAULT_SETTINGS, NO_FRAME_VIEW } from './views';

/** What lies over a battle: nothing, the pause menu, settings (from the pause menu), or the
 * full radio log. */
export type Overlay = 'none' | 'pause' | 'settings' | 'radioLog';

/** A battle is a mission, or the tutorial's (plan M12): the pause menu and the debrief
 * differ. */
export type BattleMode = 'mission' | 'tutorial';

/** Which screen is up (plan M11.1, Decision 3). Set only by `app/flow.ts`. The battle is
 * prep or the assault, as the snapshot says. */
export type Screen =
  | { kind: 'loading' }
  | { kind: 'title'; overlay: 'none' | 'settings' }
  | { kind: 'missions' }
  | { kind: 'briefing'; mission: MissionId }
  | { kind: 'battle'; mission: MissionId; mode: BattleMode; overlay: Overlay }
  | { kind: 'debrief'; mission: MissionId; mode: BattleMode };

/** Something for sale: an index into the catalog's units or structures. */
export type PaletteItem = {
  index: number;
  /** The content id (`rifle_squad`, `sandbags`). */
  id: string;
  name: string;
  /** The least it costs (a squad, a piece, the shortest line). */
  cost: number;
  /** Its price as the palette shows it (`85`, `5/2 m`). */
  price: string;
  /** Soldiers per squad (a unit); 0 for a structure. */
  soldiers: number;
  /** How it's placed: a squad (in a zone or building), a gun (at a point, facing a way), a
   * structure's piece, or a line. */
  shape: 'squad' | 'gun' | 'fixed' | 'line';
  card: CardView;
  /** A unit or structure the mission limits: the most the player may have, and how many they
   * have (standing, or a site). */
  limit?: { most: number; have: number };
};

/** The card shown next to the palette while an item is picked: what it's for, its
 * numbers, what it's good against and what beats it. */
export type CardView = {
  role: string;
  stats: { label: string; value: string }[];
  strong: string[];
  weak: string[];
};

/** What the player has placed in prep, and what it cost. */
export type PlacedView = { squads: number; squadCost: number; structures: number; structureCost: number };

/** The mission's state, as the HUD shows it. */
export type MissionView = {
  phase: Phase;
  /** The budget left (the viewer's); in the assault, its Supplies. */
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
  placed: PlacedView;
  /** The sectors to keep, as indices into the map's sectors. */
  keep: number[];
};

/** The attack's waves, as the top bar shows them. */
export type WavesInfo = {
  arrived: number;
  total: number;
  /** Game seconds to the next wave at the current momentum; undefined when none is coming. */
  nextSeconds: number | undefined;
};

/** A sector, as the top bar's strip and the minimap show it. */
export type SectorState = { name: string; holder: Holder; contested: boolean };

export type SquadCounts = { total: number } & Record<SquadStatus, number>;

/** What's selected, as the panels describe it. */
export type SelectionView =
  | SquadSelection
  | GroupSelection
  | { kind: 'zone'; squads: number }
  | { kind: 'structure'; name: string };

/** A selected squad. */
export type SquadSelection = {
  kind: 'squad';
  /** The unit's name (`Rifle squad`) and id (`rifle_squad`). */
  unit: string;
  unitId: string;
  /** `Rifle squad 3`: numbered per unit in the order the player's squads were bought. */
  name: string;
  /** The sector its centroid stands in. */
  sector: string | undefined;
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
  /** What a left click orders it to do: assault, once armed; advance is the right click's. */
  next: 'advance' | 'assault';
  /** Whether it can be ordered anywhere at all (an AT gun, once placed, can't). */
  moves: boolean;
  /** What it can build now (engineers of the viewer's, in the assault): each line structure
   * the mission has and how long this squad takes per cell, s. */
  builds: BuildOption[];
};

/** Several selected squads: how many, whether any of them moves, and whether Assault is
 * armed for them. */
export type GroupSelection = { kind: 'group'; count: number; moves: boolean; next: 'advance' | 'assault' };

/** What engineers can build in the assault, and how long it takes them: per cell of a line,
 * or for a whole fixed shape (an AT field). */
export type BuildOption = { structure: number; name: string; seconds: number; per: 'cell' | 'piece' };

/** A unit the player can buy during the assault (plan M24): its prep card's item, when it can
 * be bought again, and why it can't be bought at all now. */
export type RecruitItem = PaletteItem & {
  /** Game seconds until it's ready (0: now), and the full cooldown. */
  readySeconds: number;
  cooldown: number;
  /** In the sim's words (no command post, its limit, too many squads, too dear); none when
   * it can be bought, or only waits for its cooldown. */
  blocked: string | undefined;
};

/** One button of the ability bar, in the mission's order (hotkey: its position + 1). */
export type AbilityItem = {
  /** Index into the catalog's abilities. */
  index: number;
  /** The content id (`artillery_barrage`). */
  id: string;
  name: string;
  /** Game seconds until it's ready (0: now), and the full cooldown (an asset's reload). */
  readySeconds: number;
  cooldown: number;
  /** Cast from buildings (plan M15): how many are ready of how many stand, and the ammo
   * left over them (none: unlimited). None for an ability without them. */
  assets: { ready: number; standing: number; ammo: number | undefined } | undefined;
  /** Why it can't be cast at all now (no building, every gun empty), in the sim's words;
   * none when it can (or only waits for a reload). */
  blocked: string | undefined;
};

/** A line on the radio: the enemy commander's reports and strikes (red), news of the front
 * (blue). */
export type RadioLine = {
  /** Counts up with every line, so the newest can be told apart. */
  id: number;
  /** Game seconds of the assault when it came. */
  at: number;
  text: string;
  kind: 'enemy' | 'news';
};

/** How many lines the radio handset shows. */
export const RADIO_LENGTH = 4;

/** The enemy's first wave, as the prep Intel panel tells it (`app/prepIntelText.ts`). */
export type PrepIntel = {
  /** `First wave: 29 squads and 4 armored vehicles from the east.` */
  summary: string;
  roads: { road: string; what: string; armor: boolean }[];
};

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
  /** The battle Quit to title left in the worker, paused: Continue shows it again. */
  suspended: MissionId | undefined;
  /** The missions screen's highlighted card (the last mission played, by default). */
  highlight: MissionId | undefined;
  missions: MissionCard[];
  /** The maps made in the editor and their missions. */
  yourMaps: YourMap[];
  title: TitleView;
  /** The map as a picture, once it has loaded. */
  picture: MapPicture | undefined;
  briefing: BriefingView | undefined;
  /** In a mission with an objective, once the sim is running. */
  objective: ObjectiveView | undefined;
  /** After the battle was decided. */
  debrief: DebriefView | undefined;
  sim: SimView;
  /** What the battlefield's frames and the sim's ticks cost, sampled twice a second. */
  frame: FrameView;
  /** The camera's zoom relative to the fitted view (1 = the whole map). */
  zoom: number;
  /** The camera's view, in meters. */
  camera: WorldRect | undefined;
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
  /** Per sector, in map order (territory is public). */
  sectors: SectorState[];
  /** Why the player's last command was refused, for a few seconds. */
  notice: string | undefined;
  /** The enemy commander's plan, as its reports tell it (from the snapshot). */
  intel: IntelView;
  /** Every radio line this battle, newest first (the handset shows `RADIO_LENGTH`). */
  radio: RadioLine[];
  /** The enemy's first wave, in prep. */
  prepIntel: PrepIntel | undefined;
  /** What the viewer buys with. */
  supplies: SuppliesView;
  /** The units the player can buy in the assault (none in a battle that sells none). */
  recruits: RecruitItem[];
  /** The Recruit panel, in the assault: open, or folded to its head. */
  recruitPanel: 'shown' | 'hidden';
  /** The viewer's abilities, in the mission's order. */
  abilities: AbilityItem[];
  settings: Settings;
  best: BestMedals;
  /** The debug panel (`?debug` or F3). */
  debugPanel: 'shown' | 'hidden';
  /** The tutorial's card and its holes, or the battle running under it. */
  tutorial: TutorialView;
  /** Whether the tutorial was finished: until then the title marks it. */
  tutorialProgress: TutorialProgress;
  /** The mission the tutorial leads to, and its name (its debrief's last button). */
  tutorialNext: { mission: MissionId; name: string } | undefined;
  setScreen: (screen: Screen) => void;
  setSuspended: (suspended: MissionId | undefined) => void;
  setHighlight: (highlight: MissionId | undefined) => void;
  setMissions: (missions: MissionCard[]) => void;
  setYourMaps: (yourMaps: YourMap[]) => void;
  setTitle: (title: TitleView) => void;
  setPicture: (picture: MapPicture | undefined) => void;
  setBriefing: (briefing: BriefingView | undefined) => void;
  setObjective: (objective: ObjectiveView | undefined) => void;
  setDebrief: (debrief: DebriefView | undefined) => void;
  setSim: (sim: SimView) => void;
  setFrame: (frame: FrameView) => void;
  setZoom: (zoom: number) => void;
  setCamera: (camera: WorldRect | undefined) => void;
  setView: (view: View) => void;
  setTool: (tool: ToolState) => void;
  setSelection: (selection: SelectionView | undefined) => void;
  setSquads: (squads: SquadCounts) => void;
  setBattle: (battle: BattleView) => void;
  setEvents: (events: string[]) => void;
  setMission: (mission: MissionView) => void;
  setSectors: (sectors: SectorState[]) => void;
  setNotice: (notice: string | undefined) => void;
  setIntel: (intel: IntelView) => void;
  setRadio: (radio: RadioLine[]) => void;
  setPrepIntel: (prepIntel: PrepIntel | undefined) => void;
  setSupplies: (supplies: SuppliesView) => void;
  setRecruits: (recruits: RecruitItem[]) => void;
  setRecruitPanel: (recruitPanel: 'shown' | 'hidden') => void;
  setAbilities: (abilities: AbilityItem[]) => void;
  setSettings: (settings: Settings) => void;
  setBest: (best: BestMedals) => void;
  setDebugPanel: (debugPanel: 'shown' | 'hidden') => void;
  setTutorial: (tutorial: TutorialView) => void;
  setTutorialProgress: (tutorialProgress: TutorialProgress) => void;
  setTutorialNext: (tutorialNext: { mission: MissionId; name: string } | undefined) => void;
};

/** Whether the player can recruit now: in the assault of a battle that sells units. The
 * tutorial doesn't teach it yet (M28), so it stays out of there. */
export function canRecruit(vm: Pick<ViewModel, 'mission' | 'recruits' | 'screen'>): boolean {
  const tutorial = vm.screen.kind === 'battle' && vm.screen.mode === 'tutorial';
  return vm.mission?.phase === 'assault' && vm.recruits.length > 0 && !tutorial;
}

export const NO_TUTORIAL: TutorialView = { kind: 'off' };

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
  building: 0,
  unknown: 0,
};
export const NO_BATTLE: BattleView = { seen: [0, 0], killed: [0, 0], shotsPerSecond: 0 };
export const NO_TITLE: TitleView = { tagline: '', backdrop: { src: '', focus: '50% 50%', caption: undefined }, platform: 'web' };

export const useViewModel = create<ViewModel>()((set) => ({
  screen: { kind: 'loading' },
  suspended: undefined,
  highlight: undefined,
  missions: [],
  yourMaps: [],
  title: NO_TITLE,
  picture: undefined,
  briefing: undefined,
  objective: undefined,
  debrief: undefined,
  sim: { kind: 'loading' },
  frame: NO_FRAME_VIEW,
  zoom: 1,
  camera: undefined,
  view: DEFAULT_VIEW,
  tool: { kind: 'select' },
  selection: undefined,
  squads: NO_SQUADS,
  battle: NO_BATTLE,
  events: [],
  mission: undefined,
  sectors: [],
  notice: undefined,
  intel: QUIET,
  radio: [],
  prepIntel: undefined,
  supplies: NO_SUPPLIES,
  recruits: [],
  recruitPanel: 'hidden',
  abilities: [],
  settings: DEFAULT_SETTINGS,
  best: {},
  debugPanel: 'hidden',
  tutorial: NO_TUTORIAL,
  tutorialProgress: 'new',
  tutorialNext: undefined,
  setScreen: (screen) => set({ screen }),
  setSuspended: (suspended) => set({ suspended }),
  setHighlight: (highlight) => set({ highlight }),
  setMissions: (missions) => set({ missions }),
  setYourMaps: (yourMaps) => set({ yourMaps }),
  setTitle: (title) => set({ title }),
  setPicture: (picture) => set({ picture }),
  setBriefing: (briefing) => set({ briefing }),
  setObjective: (objective) => set({ objective }),
  setDebrief: (debrief) => set({ debrief }),
  setSim: (sim) => set({ sim }),
  setFrame: (frame) => set({ frame }),
  setZoom: (zoom) => set({ zoom }),
  setCamera: (camera) => set({ camera }),
  setView: (view) => set({ view }),
  setTool: (tool) => set({ tool }),
  setSelection: (selection) => set({ selection }),
  setSquads: (squads) => set({ squads }),
  setBattle: (battle) => set({ battle }),
  setEvents: (events) => set({ events }),
  setMission: (mission) => set({ mission }),
  setSectors: (sectors) => set({ sectors }),
  setNotice: (notice) => set({ notice }),
  setIntel: (intel) => set({ intel }),
  setRadio: (radio) => set({ radio }),
  setPrepIntel: (prepIntel) => set({ prepIntel }),
  setSupplies: (supplies) => set({ supplies }),
  setRecruits: (recruits) => set({ recruits }),
  setRecruitPanel: (recruitPanel) => set({ recruitPanel }),
  setAbilities: (abilities) => set({ abilities }),
  setSettings: (settings) => set({ settings }),
  setBest: (best) => set({ best }),
  setDebugPanel: (debugPanel) => set({ debugPanel }),
  setTutorial: (tutorial) => set({ tutorial }),
  setTutorialProgress: (tutorialProgress) => set({ tutorialProgress }),
  setTutorialNext: (tutorialNext) => set({ tutorialNext }),
}));
