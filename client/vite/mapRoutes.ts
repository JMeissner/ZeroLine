// The map editor's file routes, on the dev and preview servers (mapFiles.ts wires them in).
// Every route that names a shipped map, as source or target, answers 403.
//
//   GET    /__maps/list                         [{ name, modified, missions }]
//   GET    /__maps/svg/<name>                   the built picture (content/maps/<name>.svg)
//   GET    /__maps/file/<name>                  the source's text
//   PUT    /__maps/file/<name>                  writes it atomically; `?new` refuses to replace (409)
//   DELETE /__maps/file/<name>                  the source, its built files, templates and missions
//   POST   /__maps/copy/<from>?to=<to>          a copy (with its templates; `&missions` too), built
//   POST   /__maps/rename/<from>?to=<to>        moved with its templates and missions, built anew
//   GET    /__maps/templates/<map>              the tracing images' sidecar ({ templates: [] })
//   PUT    /__maps/templates/<map>              writes the sidecar
//   GET    /__maps/templates/<map>/<file>       an image; PUT writes one, DELETE removes it
//   GET    /__maps/missions/<map>               [{ id, name, modified }]
//   GET    /__maps/mission/<map>/<id>           a mission's text; PUT (`?new`) and DELETE as for maps
import { existsSync } from 'node:fs';
import { mkdir, readdir, readFile, rm, stat } from 'node:fs/promises';
import type { IncomingMessage, ServerResponse } from 'node:http';
import { join } from 'node:path';
import { atomicWrite, HttpError, isShipped, type MapDirs, NAME, SIDECAR, SUFFIX, TEMPLATES } from './mapDirs.ts';
import { copyMap, deleteMap, renameMap } from './mapMoves.ts';

/** An image a template may be: the name is checked, and so is the size. */
const IMAGE = /^[a-z0-9][a-z0-9._-]*\.(png|jpe?g|webp)$/i;
const IMAGE_TYPES: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp' };
const MAX_IMAGE_BYTES = 30 * 1024 * 1024;
const MAX_TEXT_BYTES = 20 * 1024 * 1024;

export type ListedMap = { name: string; modified: number; missions: number };
export type ListedMission = { id: string; name: string; modified: number };

/** What a route did that others should hear about. */
export type Done = { kind: 'saved'; name: string } | { kind: 'none' };

/** Answers `req` if it's one of the routes; `undefined` if it isn't. */
export async function route(dirs: MapDirs, req: IncomingMessage, res: ServerResponse, url: URL): Promise<Done | undefined> {
  const parts = url.pathname.slice('/__maps/'.length).split('/').map(decodeURIComponent);
  const [kind, a, b] = parts;
  const method = req.method ?? 'GET';
  const named = (n: string | undefined): string => {
    if (n === undefined || !NAME.test(n)) throw new HttpError(404, `no such map: ${n ?? ''}`);
    if (isShipped(dirs, n)) throw new HttpError(403, `${n} ships with the game`);
    return n;
  };
  const source = (n: string) => join(dirs.maps, `${n}${SUFFIX}`);

  switch (kind) {
    case 'list':
      return json(res, await listMaps(dirs));
    case 'svg': {
      const name = named(a);
      return send(res, 200, await readOr404(join(dirs.built, `${name}.svg`)), 'image/svg+xml');
    }
    case 'file': {
      const name = named(a);
      if (method === 'GET') return send(res, 200, await readOr404(source(name)), 'application/json; charset=utf-8');
      if (method === 'PUT') {
        await writeJson(source(name), await body(req, MAX_TEXT_BYTES), url.searchParams.has('new'));
        reply(res, 200, 'saved');
        return { kind: 'saved', name };
      }
      if (method === 'DELETE') {
        await deleteMap(dirs, name);
        return ok(res, 'deleted');
      }
      throw new HttpError(405, 'GET, PUT or DELETE');
    }
    case 'copy':
    case 'rename': {
      if (method !== 'POST') throw new HttpError(405, 'POST');
      const from = named(a);
      const to = named(url.searchParams.get('to') ?? undefined);
      if (kind === 'copy') await copyMap(dirs, from, to, url.searchParams.has('missions'));
      else await renameMap(dirs, from, to);
      reply(res, 200, kind === 'copy' ? 'copied' : 'renamed');
      return { kind: 'saved', name: to };
    }
    case 'templates': {
      const map = named(a);
      const folder = join(dirs.maps, TEMPLATES, map);
      if (b === undefined) {
        if (method === 'GET') {
          const text = existsSync(join(folder, SIDECAR)) ? await readFile(join(folder, SIDECAR), 'utf8') : '{ "templates": [] }';
          return send(res, 200, text, 'application/json; charset=utf-8');
        }
        if (method === 'PUT') {
          await mkdir(folder, { recursive: true });
          await writeJson(join(folder, SIDECAR), await body(req, MAX_TEXT_BYTES), false);
          return ok(res, 'saved');
        }
        throw new HttpError(405, 'GET or PUT');
      }
      if (!IMAGE.test(b)) throw new HttpError(400, 'an image is a .png, .jpg or .webp with a plain name');
      const file = join(folder, b);
      if (method === 'GET') return send(res, 200, await readOr404(file), IMAGE_TYPES[b.split('.').pop()?.toLowerCase() ?? ''] ?? 'application/octet-stream');
      if (method === 'PUT') {
        await mkdir(folder, { recursive: true });
        await atomicWrite(file, await body(req, MAX_IMAGE_BYTES));
        return ok(res, 'saved');
      }
      if (method === 'DELETE') {
        await rm(file, { force: true });
        return ok(res, 'deleted');
      }
      throw new HttpError(405, 'GET, PUT or DELETE');
    }
    case 'missions':
      return json(res, await listMissions(dirs, named(a)));
    case 'mission': {
      const map = named(a);
      if (b === undefined || !NAME.test(b)) throw new HttpError(404, `no such mission: ${b ?? ''}`);
      const file = join(dirs.missions, map, `${b}.json`);
      if (method === 'GET') return send(res, 200, await readOr404(file), 'application/json; charset=utf-8');
      if (method === 'PUT') {
        await mkdir(join(dirs.missions, map), { recursive: true });
        await writeJson(file, await body(req, MAX_TEXT_BYTES), url.searchParams.has('new'));
        return ok(res, 'saved');
      }
      if (method === 'DELETE') {
        await rm(file, { force: true });
        await rm(join(dirs.missions, map, `${b}.example.json`), { force: true });
        return ok(res, 'deleted');
      }
      throw new HttpError(405, 'GET, PUT or DELETE');
    }
    default:
      return undefined;
  }
}

/** Every map that doesn't ship, by name, with when it last changed and how many missions it
 * has. */
export async function listMaps(dirs: MapDirs): Promise<ListedMap[]> {
  const files = existsSync(dirs.maps) ? await readdir(dirs.maps) : [];
  const names = files
    .filter((f) => f.endsWith(SUFFIX))
    .map((f) => f.slice(0, -SUFFIX.length))
    .filter((n) => NAME.test(n) && !isShipped(dirs, n))
    .sort();
  return Promise.all(
    names.map(async (name) => ({
      name,
      modified: (await stat(join(dirs.maps, `${name}${SUFFIX}`))).mtimeMs,
      missions: (await missionIds(dirs, name)).length,
    })),
  );
}

async function missionIds(dirs: MapDirs, map: string): Promise<string[]> {
  const folder = join(dirs.missions, map);
  if (!existsSync(folder)) return [];
  return (await readdir(folder))
    .filter((f) => f.endsWith('.json') && !f.endsWith('.example.json'))
    .map((f) => f.slice(0, -'.json'.length))
    .filter((id) => NAME.test(id))
    .sort();
}

async function listMissions(dirs: MapDirs, map: string): Promise<ListedMission[]> {
  const ids = await missionIds(dirs, map);
  return Promise.all(
    ids.map(async (id) => {
      const file = join(dirs.missions, map, `${id}.json`);
      let name = id;
      try {
        const parsed = JSON.parse(await readFile(file, 'utf8')) as { briefing?: { name?: unknown } };
        if (typeof parsed.briefing?.name === 'string') name = parsed.briefing.name;
      } catch {
        // Not JSON yet: listed by its id.
      }
      return { id, name, modified: (await stat(file)).mtimeMs };
    }),
  );
}

async function readOr404(file: string): Promise<Buffer> {
  try {
    return await readFile(file);
  } catch {
    throw new HttpError(404, 'not found');
  }
}

/** Writes JSON text beside the file and renames it over, so a reader never sees half a
 * file; `fresh` refuses to replace one. */
async function writeJson(file: string, data: Buffer, fresh: boolean): Promise<void> {
  if (fresh && existsSync(file)) throw new HttpError(409, 'one with this name exists');
  try {
    JSON.parse(data.toString('utf8'));
  } catch {
    throw new HttpError(400, 'not JSON');
  }
  await atomicWrite(file, data);
}

async function body(req: IncomingMessage, max: number): Promise<Buffer> {
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of req) {
    size += (chunk as Buffer).length;
    if (size > max) throw new HttpError(413, `more than ${Math.round(max / 1024 / 1024)} MB`);
    chunks.push(chunk as Buffer);
  }
  return Buffer.concat(chunks);
}

function json(res: ServerResponse, value: unknown): Done {
  return send(res, 200, JSON.stringify(value), 'application/json');
}

function send(res: ServerResponse, status: number, data: Buffer | string, type: string): Done {
  res.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store' });
  res.end(data);
  return { kind: 'none' };
}

function ok(res: ServerResponse, message: string): Done {
  reply(res, 200, message);
  return { kind: 'none' };
}

export function reply(res: ServerResponse, status: number, message: string): void {
  res.writeHead(status, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end(message);
}
