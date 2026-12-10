// The screens' views (menus, briefing, objective, debrief): what the UI shows of them. Data
// only; `store.ts` re-exports them.
import type { Tier } from '../bridge/protocol';

/** A mission's id: its key in `app/start.ts`'s list (`river-town`). */
export type MissionId = string;

/** The player's settings (`app/settings.ts`). */
export type Settings = {
  /** The master volume, 0–100. */
  volume: number;
  /** The battle's and the interface's sounds, 0–100 (under the master). */
  effects: number;
  /** The music, 0–100 (under the master). */
  music: number;
  /** Mute: off silences everything and keeps the volumes. */
  sound: 'on' | 'off';
  keyHints: 'show' | 'hide';
  quality: 'high' | 'low';
  /** The frame meter over the battle (F2). */
  frameMeter: 'show' | 'hide';
};

export const DEFAULT_SETTINGS: Settings = { volume: 45, effects: 100, music: 60, sound: 'on', keyHints: 'show', quality: 'high', frameMeter: 'hide' };

/** What the last half second cost, for the frame meter (ms but `fps` and `ticksPerSecond`).
 * `drawMs`: the battlefield's layers; `renderMs`: Pixi's render (CPU side); `stepMs`: one
 * sim tick in the worker. */
export type FrameView = {
  fps: number;
  frameMs: number;
  worstMs: number;
  drawMs: number;
  renderMs: number;
  slowest: { layer: string; ms: number } | undefined;
  /** Sim ticks that arrived per second. */
  ticksPerSecond: number;
};

export const NO_FRAME_VIEW: FrameView = { fps: 0, frameMs: 0, worstMs: 0, drawMs: 0, renderMs: 0, slowest: undefined, ticksPerSecond: 0 };

/** The best medal won per mission. */
export type BestMedals = Readonly<Record<MissionId, Tier>>;

/** Who holds a sector. */
export type Holder = 'defender' | 'attacker';

/** A map made in the editor, with its missions (`content/missions/<map>/<id>.json`), for
 * the mission list's Your maps. */
export type YourMap = {
  /** The map's file name (`test-valley`). */
  map: string;
  title: string;
  /** The map's picture's URL, once it's known. */
  picture: string | undefined;
  missions: { id: MissionId; name: string; objective: string; brief: string }[];
};

/** A mission's card in the list, and its briefing's menu copy (`content/menu.json` and the
 * setup; no sim needed). */
export type MissionCard = {
  id: MissionId;
  /** 1, 2, … in the list's order. */
  n: number;
  /** The mission's name (`Hold the line`). */
  name: string;
  /** The map's name (`River town`). */
  map: string;
  /** The objective in one line: `Hold West road and Church hill for 10:00`. */
  objective: string;
  /** The question the map asks: `Where do you hold the river?`. */
  question: string;
  brief: string;
  length: string;
  enemy: string;
  budget: number;
  /** The player's abilities, by name. */
  abilities: string[];
  /** `640 × 400 m`. */
  area: string;
  /** The mission's own map as a picture (a mission may play on another map than the one
   * loaded); undefined until it has loaded. */
  picture: MapPicture | undefined;
  /** Per sector, in map order: who holds it at the start. */
  territory: Holder[];
  /** The sectors to keep, as indices into the map's sectors. */
  keep: number[];
  /** Whether it ships an example defense (`content/missions/<id>.example.json`). */
  example: boolean;
};

/** The title screen's copy and backdrop (`content/menu.json`). */
export type TitleView = {
  tagline: string;
  backdrop: { src: string; focus: string; caption: string | undefined };
  /** The desktop build has a Quit. */
  platform: 'web' | 'desktop';
};

/** The map as a picture, for the minimap and the cards (`app/mapPicture.ts`): the map's own
 * SVG, and each sector's cells as an SVG path, in cells. */
export type MapPicture = {
  width: number;
  height: number;
  /** Meters per cell. */
  cellSize: number;
  /** The URL of the map as drawn (`content/maps/<name>.svg`). */
  ground: string;
  sectors: string[];
  /** Each border between two sectors (`a < b`), as an SVG path in cells. */
  borders: { a: number; b: number; path: string }[];
};

/** A rectangle in world meters (the camera's view). */
export type WorldRect = { x: number; y: number; width: number; height: number };

/** A rectangle on the screen, px. */
export type ScreenRect = { x: number; y: number; width: number; height: number };

/** A tutorial card, as the overlay shows it (plan M12). */
export type TutorialCard = {
  /** The step's id in `content/tutorial.json` (the e2e test answers by it). */
  id: string;
  text: string;
  /** Its place among the cards, from 1, and how many there are. */
  n: number;
  of: number;
  /** Read it (Next), do what it asks (a command), or the last card (no Next). */
  act: 'read' | 'do' | 'end';
  /** Why the last try didn't count: the step's hint, or the sim's reason. */
  problem: string | undefined;
  /** Whether the dim takes the clicks outside the holes. */
  lock: 'locked' | 'open';
};

/** The tutorial, as the overlay shows it: off, a card over what it points at, or the battle
 * running with the card down (fast-forwarding, or at the player's pace). */
export type TutorialView =
  | { kind: 'off' }
  | { kind: 'card'; card: TutorialCard; holes: ScreenRect[] }
  | { kind: 'running'; pace: 'fast' | 'normal' };

/** Whether the tutorial was played to its end (`app/progress.ts`). */
export type TutorialProgress = 'new' | 'done';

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
  /** The bridge's middle, m: where its Blow button goes. */
  at: { x: number; y: number };
};

/** The objective and its clock, in the assault. */
export type ObjectiveView = {
  /** `Hold West road and Church hill`. */
  text: string;
  /** Game seconds left on its clock; undefined when none runs. */
  secondsLeft: number | undefined;
  charges: BridgeCharge[];
};

/** A sector the attacker took from the player, numbered as on the map, and why it went. */
export type BreakView = { n: number; sector: string; at: string; why: string[] };

/** One mark of the debrief's timeline. */
export type TimelineMark = {
  /** Game seconds of the assault. */
  at: number;
  /** `5:40`. */
  time: string;
  label: string;
  kind: 'start' | 'wave' | 'break' | 'report' | 'end';
};

/** The debrief, as text (`app/debriefText.ts`). */
export type DebriefView = {
  outcome: 'won' | 'lost';
  /** `River town · Hold the line`. */
  mission: string;
  /** `Old town fell at 11:20` / `Held until 10:00`. */
  title: string;
  /** How it went: the breach, and every loss after it. */
  story: string[];
  /** How the enemy fought: its tactics, when it changed and why, its failed pushes (none
   * when the waves were scripted). */
  enemy: string[];
  /** Game seconds held, and the objective's seconds. */
  held: number;
  seconds: number;
  /** `3:40 short`, `held to the end`, `4:10 to spare`. */
  heldNote: string;
  /** A win's score: one line per term, and the total, and its tier. */
  card: { label: string; points: number }[] | undefined;
  total: number | undefined;
  tier: Tier | undefined;
  breaks: BreakView[];
  /** The attacker's momentum, once per game second of the assault, 0–1. */
  momentum: number[];
  /** The seconds of the breaks, for the chart's rules. */
  breakSeconds: number[];
  timeline: TimelineMark[];
  stats: { label: string; value: string }[];
};
