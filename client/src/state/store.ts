// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import type { Speed } from '../bridge/protocol';

export type SimView =
  | { kind: 'loading' }
  | {
      kind: 'running';
      tick: number;
      agentCount: number;
      /** The speed the worker reports it runs at (not the last button pressed). */
      speed: Speed;
      stepMs: number;
    }
  | { kind: 'failed'; message: string };

export type ViewModel = {
  sim: SimView;
  /** Battlefield frames per second, sampled a few times a second. */
  fps: number;
  setSim: (sim: SimView) => void;
  setFps: (fps: number) => void;
};

export const useViewModel = create<ViewModel>()((set) => ({
  sim: { kind: 'loading' },
  fps: 0,
  setSim: (sim) => set({ sim }),
  setFps: (fps) => set({ fps }),
}));
