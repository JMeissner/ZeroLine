import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** Where the preview server keeps the map editor's files during the e2e tests (not
 * test-results/, which Playwright empties when a run starts): the sources (and their
 * templates/), the missions and the built maps. */
export const EDITOR_MAPS = join(tmpdir(), 'zeroline-editor-maps');
export const EDITOR_MISSIONS = join(EDITOR_MAPS, 'missions');
export const EDITOR_BUILT = join(EDITOR_MAPS, 'built');

const ROOT = new URL('..', import.meta.url);

/** A fresh copy of a source under `name` in the editor's folder: `practice-field` (three
 * sectors, a river with a bridge, an entry in the east) or `river-town`. */
export function fixtureMap(name: string, from: 'practice-field' | 'river-town' = 'practice-field'): string {
  mkdirSync(EDITOR_MAPS, { recursive: true });
  const file = join(EDITOR_MAPS, `${name}.map.json`);
  if (from === 'river-town') copyFileSync(new URL(`maps-src/${from}.map.json`, ROOT), file);
  else writeFileSync(file, readFileSync(new URL(`maps-src/${from}.map.json`, ROOT), 'utf8').replace('"name": "Practice field"', `"name": "${name}"`));
  return file;
}

/** Removes a map the tests made, with its templates and missions. */
export function removeMap(name: string): void {
  rmSync(join(EDITOR_MAPS, `${name}.map.json`), { force: true });
  rmSync(join(EDITOR_MAPS, 'templates', name), { recursive: true, force: true });
  rmSync(join(EDITOR_MISSIONS, name), { recursive: true, force: true });
}
