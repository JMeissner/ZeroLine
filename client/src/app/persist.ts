// Where the client keeps what outlives a session: settings and best medals (plan M11.1,
// Decision 13). Two implementations: the browser's `localStorage`, and a map for tests.

export interface Persist {
  read(key: string): string | undefined;
  write(key: string, value: string): void;
}

/** `localStorage`; a storage that throws (private mode, quota) reads as empty and drops
 * writes. */
export function localPersist(storage: Storage = window.localStorage): Persist {
  return {
    read(key) {
      try {
        return storage.getItem(key) ?? undefined;
      } catch {
        return undefined;
      }
    },
    write(key, value) {
      try {
        storage.setItem(key, value);
      } catch {
        // Not kept; the game goes on.
      }
    },
  };
}

/** Kept in memory: for tests. */
export function memoryPersist(entries: Record<string, string> = {}): Persist & { entries: Map<string, string> } {
  const map = new Map(Object.entries(entries));
  return {
    entries: map,
    read: (key) => map.get(key),
    write: (key, value) => void map.set(key, value),
  };
}

/** The stored JSON under `key`, or undefined when there's none or it doesn't parse. */
export function readJson(persist: Persist, key: string): unknown {
  const text = persist.read(key);
  if (text === undefined) return undefined;
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return undefined;
  }
}
