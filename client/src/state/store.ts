// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import type { Speed, SquadRef } from '../bridge/protocol';
import type { SquadStatus } from '../bridge/snapshot';

export type SimView =
  | { kind: 'loading' }
  | {
      kind: 'running';
      /** The map the sim accepted. */
      mapName: string;
      tick: number;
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
export type SelectionView = { unit: string; side: 'attacker' | 'defender'; status: SquadStatus };

export type ViewModel = {
  sim: SimView;
  /** Battlefield frames per second, sampled a few times a second. */
  fps: number;
  /** The camera's zoom relative to the fitted view (1 = the whole map). */
  zoom: number;
  tool: ToolState;
  selection: SelectionView | undefined;
  squads: SquadCounts;
  /** The latest presentation events as text, oldest first. */
  events: string[];
  setSim: (sim: SimView) => void;
  setFps: (fps: number) => void;
  setZoom: (zoom: number) => void;
  setTool: (tool: ToolState) => void;
  setSelection: (selection: SelectionView | undefined) => void;
  setSquads: (squads: SquadCounts) => void;
  setEvents: (events: string[]) => void;
};

export const NO_SQUADS: SquadCounts = { total: 0, holding: 0, moving: 0, arrived: 0, noRoute: 0 };

export const useViewModel = create<ViewModel>()((set) => ({
  sim: { kind: 'loading' },
  fps: 0,
  zoom: 1,
  tool: { kind: 'idle' },
  selection: undefined,
  squads: NO_SQUADS,
  events: [],
  setSim: (sim) => set({ sim }),
  setFps: (fps) => set({ fps }),
  setZoom: (zoom) => set({ zoom }),
  setTool: (tool) => set({ tool }),
  setSelection: (selection) => set({ selection }),
  setSquads: (squads) => set({ squads }),
  setEvents: (events) => set({ events }),
}));
