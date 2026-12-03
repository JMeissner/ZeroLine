// Crash safety: every change to the open map (and mission) is mirrored, a second after it
// settles, to localStorage as `{ text, base, at }` (`base`: the saved text it started from)
// under `zeroline.editor.unsaved.<map>` (`.<map>/<id>` for a mission). Saving or dropping
// the edits clears it. When the file opens again and the mirror differs from the disk, a
// banner offers the edits back: Restore applies them as one undo step.
import type { Doc } from './doc/doc';
import { currentDoc, isDirty, useEditor } from './doc/store';

const PREFIX = 'zeroline.editor.unsaved.';
const SETTLE_MS = 1000;

export type Mirror = { text: string; base: string; at: number };

/** What to offer when a file opens with `mirror` left behind and `disk` on disk. */
export type Offer = { kind: 'none' } | { kind: 'offer'; text: string; at: number; diskChanged: boolean };

export function decide(mirror: Mirror | undefined, disk: string): Offer {
  if (!mirror || mirror.text === disk) return { kind: 'none' };
  return { kind: 'offer', text: mirror.text, at: mirror.at, diskChanged: mirror.base !== disk };
}

export function readMirror(storage: Pick<Storage, 'getItem'>, key: string): Mirror | undefined {
  try {
    const m = JSON.parse(storage.getItem(PREFIX + key) ?? 'null') as Partial<Mirror> | null;
    return m && typeof m.text === 'string' && typeof m.base === 'string' && typeof m.at === 'number' ? { text: m.text, base: m.base, at: m.at } : undefined;
  } catch {
    return undefined;
  }
}

export function writeMirror(storage: Pick<Storage, 'setItem' | 'removeItem'>, key: string, mirror: Mirror | undefined): void {
  try {
    if (mirror) storage.setItem(PREFIX + key, JSON.stringify(mirror));
    else storage.removeItem(PREFIX + key);
  } catch {
    // Storage full or off: the edits are only in memory, as before.
  }
}

/** Waits until calls stop for `ms`, then runs the last one. */
export function settle(ms: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (run: () => void) => {
    clearTimeout(timer);
    timer = setTimeout(run, ms);
  };
}

/** The open map's mirror. */
export function recovery(deps: { parse: (text: string) => Doc | string; format: (doc: Doc) => string }) {
  const editor = useEditor;
  const later = settle(SETTLE_MS);
  const name = () => {
    const f = editor.getState().file;
    return f.kind === 'open' ? f.name : undefined;
  };
  return {
    /** The document changed: mirror it once it settles, or clear the mirror when it's back
     * to what's saved. */
    changed() {
      later(() => {
        const s = editor.getState();
        const n = name();
        const doc = currentDoc(s);
        if (!n || !doc || s.file.kind !== 'open') return;
        writeMirror(localStorage, n, isDirty(s) ? { text: deps.format(doc), base: s.file.saved, at: Date.now() } : undefined);
      });
    },
    /** A map opened with `disk` as its text: offer what a closed tab left behind. */
    offer(map: string, disk: string) {
      const offer = decide(readMirror(localStorage, map), disk);
      if (offer.kind === 'none') {
        writeMirror(localStorage, map, undefined);
        return;
      }
      editor.getState().setRecovery({ kind: 'offered', what: 'map', at: offer.at, text: offer.text, diskChanged: offer.diskChanged });
    },
    restore() {
      const s = editor.getState();
      const r = s.recovery;
      if (r.kind !== 'offered' || r.what !== 'map') return;
      const doc = deps.parse(r.text);
      s.setRecovery({ kind: 'none' });
      if (typeof doc === 'string') return s.setStatus(`The unsaved edits are ${doc}`);
      s.edit(doc);
      s.setStatus('Restored the unsaved edits');
    },
    discard() {
      const n = name();
      if (n) writeMirror(localStorage, n, undefined);
      editor.getState().setRecovery({ kind: 'none' });
    },
    clear(map: string) {
      writeMirror(localStorage, map, undefined);
    },
  };
}
