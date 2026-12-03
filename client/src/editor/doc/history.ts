// Undo and redo over immutable documents (a map's, or a mission's). An edit with the same
// `group` as the one before it (a drag's every move) replaces it instead of adding a step, so
// one gesture is one undo.
import type { Doc } from './doc';

export type History<T = Doc> = {
  past: readonly T[];
  present: T;
  future: readonly T[];
  /** The group of the newest step, if it was made by a gesture still able to extend it. */
  group: string | undefined;
};

/** The most steps kept. */
export const MAX_STEPS = 200;

export function startHistory<T>(doc: T): History<T> {
  return { past: [], present: doc, future: [], group: undefined };
}

export function record<T>(history: History<T>, doc: T, group?: string): History<T> {
  if (doc === history.present) return history;
  if (group !== undefined && group === history.group) return { ...history, present: doc, future: [] };
  return { past: [...history.past, history.present].slice(-MAX_STEPS), present: doc, future: [], group };
}

export function undo<T>(history: History<T>): History<T> {
  const previous = history.past.at(-1);
  if (previous === undefined) return history;
  return { past: history.past.slice(0, -1), present: previous, future: [history.present, ...history.future], group: undefined };
}

export function redo<T>(history: History<T>): History<T> {
  if (history.future.length === 0) return history;
  const [next, ...rest] = history.future as [T, ...T[]];
  return { past: [...history.past, history.present], present: next, future: rest, group: undefined };
}
