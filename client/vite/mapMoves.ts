// Save as, rename and delete for a map with everything that belongs to it: its source, its
// tracing images (templates/<name>/), its missions (missions/<name>/) and what
// `harness map build` made of it. The routes refuse shipped names before these run.
import { existsSync } from 'node:fs';
import { cp, readFile, rename, rm } from 'node:fs/promises';
import { join } from 'node:path';
import { atomicWrite, HttpError, type MapDirs, SUFFIX, TEMPLATES, title } from './mapDirs.ts';

/** What `harness map build` writes for a map. */
const BUILT = ['.json', '.drawing.json', '.svg'];

function paths(dirs: MapDirs, name: string) {
  return {
    source: join(dirs.maps, `${name}${SUFFIX}`),
    templates: join(dirs.maps, TEMPLATES, name),
    missions: join(dirs.missions, name),
    built: BUILT.map((ext) => join(dirs.built, `${name}${ext}`)),
  };
}

function mustExist(dirs: MapDirs, from: string, to: string) {
  const a = paths(dirs, from);
  const b = paths(dirs, to);
  if (!existsSync(a.source)) throw new HttpError(404, `no map ${from}`);
  if (existsSync(b.source)) throw new HttpError(409, `a map ${to} exists`);
  return { a, b };
}

/** A copy of `from` called `to` (its title from the new name), with its templates and, with
 * `missions`, its missions. */
export async function copyMap(dirs: MapDirs, from: string, to: string, missions: boolean): Promise<void> {
  const { a, b } = mustExist(dirs, from, to);
  await atomicWrite(b.source, retitled(await readFile(a.source, 'utf8'), title(to)));
  if (existsSync(a.templates)) await cp(a.templates, b.templates, { recursive: true });
  if (missions && existsSync(a.missions)) await cp(a.missions, b.missions, { recursive: true });
}

/** Moves `from` to `to` with its templates and missions; its built files go (`to` is built
 * anew). */
export async function renameMap(dirs: MapDirs, from: string, to: string): Promise<void> {
  const { a, b } = mustExist(dirs, from, to);
  if (existsSync(b.missions) || existsSync(b.templates)) throw new HttpError(409, `${to} has missions or templates already`);
  await rename(a.source, b.source);
  if (existsSync(a.templates)) await rename(a.templates, b.templates);
  if (existsSync(a.missions)) await rename(a.missions, b.missions);
  for (const file of a.built) await rm(file, { force: true });
}

/** Removes a map and everything that belongs to it. */
export async function deleteMap(dirs: MapDirs, name: string): Promise<void> {
  const p = paths(dirs, name);
  if (!existsSync(p.source)) throw new HttpError(404, `no map ${name}`);
  await rm(p.source, { force: true });
  await rm(p.templates, { recursive: true, force: true });
  await rm(p.missions, { recursive: true, force: true });
  for (const file of p.built) await rm(file, { force: true });
}

/** The source's text with the map's own name changed, its layout kept: the map's `name` is
 * the first one in the file (`harness map` writes it second, after `format`). */
export function retitled(text: string, name: string): string {
  const parsed = JSON.parse(text) as { name?: unknown };
  const first = /"name":\s*"(?:[^"\\]|\\.)*"/.exec(text);
  if (first && (JSON.parse(`{${first[0]}}`) as { name: unknown }).name === parsed.name) {
    return text.slice(0, first.index) + `"name": ${JSON.stringify(name)}` + text.slice(first.index + first[0].length);
  }
  return `${JSON.stringify({ ...parsed, name }, null, 2)}\n`;
}
