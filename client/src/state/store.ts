// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import { DEFAULT_VIEW, type Speed, type SquadRef, type View } from '../bridge/protocol';
import type { SquadStatus } from '../bridge/snapshot';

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

/** The active tool, and what it has selected. */
export type ToolState = { kind: 'idle' } | { kind: 'move'; selected: SquadRef | undefined } | { kind: 'demolish' };
/** The tools the panel can pick. */
export type ToolChoice = Exclude<ToolState['kind'], 'idle'>;

export type SquadCounts = { total: number } & Record<SquadStatus, number>;

/** The selected squad, as the panel describes it. */
export type SelectionView = {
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
  setSim: (sim: SimView) => void;
  setFps: (fps: number) => void;
  setZoom: (zoom: number) => void;
  setView: (view: View) => void;
  setTool: (tool: ToolState) => void;
  setSelection: (selection: SelectionView | undefined) => void;
  setSquads: (squads: SquadCounts) => void;
  setBattle: (battle: BattleView) => void;
  setEvents: (events: string[]) => void;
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
  sim: { kind: 'loading' },
  fps: 0,
  zoom: 1,
  view: DEFAULT_VIEW,
  tool: { kind: 'idle' },
  selection: undefined,
  squads: NO_SQUADS,
  battle: NO_BATTLE,
  events: [],
  setSim: (sim) => set({ sim }),
  setFps: (fps) => set({ fps }),
  setZoom: (zoom) => set({ zoom }),
  setView: (view) => set({ view }),
  setTool: (tool) => set({ tool }),
  setSelection: (selection) => set({ selection }),
  setSquads: (squads) => set({ squads }),
  setBattle: (battle) => set({ battle }),
  setEvents: (events) => set({ events }),
}));
