// View-model store: what the UI shows. Data and plain setters only; no game logic.
import { create } from 'zustand';
import type { SimStatus } from '../bridge/protocol';

export type SimView = { kind: 'loading' } | { kind: 'ready'; status: SimStatus } | { kind: 'failed'; message: string };

export type ViewModel = {
  sim: SimView;
  setSim: (sim: SimView) => void;
};

export const useViewModel = create<ViewModel>()((set) => ({
  sim: { kind: 'loading' },
  setSim: (sim) => set({ sim }),
}));
