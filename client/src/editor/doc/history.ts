// Undo and redo over immutable documents. An edit with the same `group` as the one before
// it (a drag's every move) replaces it instead of adding a step, so one gesture is one undo.
import type { Doc } from './doc';

export type History = {
  past: readonly Doc[];
  present: Doc;
  future: readonly Doc[];
  /** The group of the newest step, if it was made by a gesture still able to extend it. */
  group: string | undefined;
};

/** The most steps kept. */
export const MAX_STEPS = 200;

export function startHistory(doc: Doc): History {
  return { past: [], present: doc, future: [], group: undefined };
}

export function record(history: History, doc: Doc, group?: string): History {
  if (doc === history.present) return history;
  if (group !== undefined && group === history.group) return { ...history, present: doc, future: [] };
  return { past: [...history.past, history.present].slice(-MAX_STEPS), present: doc, future: [], group };
}

export function undo(history: History): History {
  const previous = history.past.at(-1);
  if (!previous) return history;
  return { past: history.past.slice(0, -1), present: previous, future: [history.present, ...history.future], group: undefined };
}

export function redo(history: History): History {
  const next = history.future[0];
  if (!next) return history;
  return { past: [...history.past, history.present], present: next, future: history.future.slice(1), group: undefined };
}
