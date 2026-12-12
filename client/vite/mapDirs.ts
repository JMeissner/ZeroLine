// Where the map editor's files live, and which maps ship with the game (and so are hidden
// from it): `content/shipped.json`. The preview server for the e2e tests points every folder
// elsewhere with ZEROLINE_MAPS_DIR, ZEROLINE_MISSIONS_DIR and ZEROLINE_BUILT_DIR.
import { readFileSync } from 'node:fs';
import { rename, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

export const ROOT = fileURLToPath(new URL('../..', import.meta.url));

export type MapDirs = {
  /** The sources: `<name>.map.json`, and `templates/<name>/` beside them. */
  maps: string;
  /** `<map>/<id>.json` per map. */
  missions: string;
  /** What `harness map build` writes: `<name>.json`, `.drawing.json`, `.svg`. */
  built: string;
  /** The maps that ship with the game: never listed, read or written here. */
  shipped: readonly string[];
};

export const SUFFIX = '.map.json';
/** A map's name and a mission's id: lowercase words joined by `-`. */
export const NAME = /^[a-z0-9][a-z0-9-]*$/;

export function mapDirs(): MapDirs {
  return {
    maps: process.env.ZEROLINE_MAPS_DIR ?? join(ROOT, 'maps-src'),
    missions: process.env.ZEROLINE_MISSIONS_DIR ?? join(ROOT, 'content', 'missions'),
    built: process.env.ZEROLINE_BUILT_DIR ?? join(ROOT, 'content', 'maps'),
    shipped: shippedMaps(join(ROOT, 'content', 'shipped.json')),
  };
}

export function shippedMaps(file: string): string[] {
  try {
    const parsed = JSON.parse(readFileSync(file, 'utf8')) as { maps?: unknown };
    return Array.isArray(parsed.maps) ? parsed.maps.filter((m): m is string => typeof m === 'string') : [];
  } catch {
    return [];
  }
}

/** Whether `name` is a shipped map. (Its missions sit in the missions folder itself, never
 * in a map's folder, so naming the map covers them too.) */
export function isShipped(dirs: MapDirs, name: string): boolean {
  return dirs.shipped.includes(name);
}

/** `hold-the-bridge` → `Hold the bridge`. */
export function title(name: string): string {
  const words = name.replaceAll('-', ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** A map's tracing images live in `<maps>/templates/<name>/`, described by its sidecar. */
export const TEMPLATES = 'templates';
export const SIDECAR = 'templates.json';

/** A route's failure: its status and why. */
export class HttpError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

/** Writes beside the file and renames over it, so a reader never sees half a file. */
export async function atomicWrite(file: string, data: Buffer | string): Promise<void> {
  const temporary = `${file}.${process.pid}.tmp`;
  await writeFile(temporary, data);
  await replace(temporary, file);
}

/** What Windows answers to renaming over a file that someone (an editor, a virus scanner)
 * is reading just then. */
const IN_USE = ['EPERM', 'EACCES', 'EBUSY'];
const REPLACE_TRIES = 20;
const REPLACE_WAIT_MS = 25;

/** Renames over `file`, waiting for its readers to be done (0.5 s at most). */
async function replace(temporary: string, file: string): Promise<void> {
  for (let tries = 1; ; tries++) {
    try {
      return await rename(temporary, file);
    } catch (e) {
      if (tries >= REPLACE_TRIES || !IN_USE.includes((e as NodeJS.ErrnoException).code ?? '')) throw e;
    }
    await sleep(REPLACE_WAIT_MS);
  }
}
