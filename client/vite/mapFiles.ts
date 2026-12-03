// The map editor's file access (plan M11.3a, Decision 2): lists, reads and writes
// `maps-src/*.map.json` for `editor.html`, and tells the open editor when a file changes on
// disk, so edits made elsewhere (by hand, by Claude) show up live.
//
//   GET  /__maps/list           ["river-town", …]
//   GET  /__maps/file/<name>    the file's text
//   PUT  /__maps/file/<name>    writes it atomically; `?new` refuses to replace a file (409)
//   GET  /__maps/events         server-sent events: { kind: "changed", name } and, after a
//                               save on the dev server, { kind: "built", name, ok, output }
//
// On the dev server a save also runs `harness map build` on that file, so the game can play
// it. The preview server (the e2e tests) only reads and writes. `ZEROLINE_MAPS_DIR` points
// it at another folder.
import { spawn } from 'node:child_process';
import { type FSWatcher, existsSync, mkdirSync, watch } from 'node:fs';
import { readFile, readdir, rename, writeFile } from 'node:fs/promises';
import type { IncomingMessage, ServerResponse } from 'node:http';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Connect, Plugin } from 'vite';

const ROOT = fileURLToPath(new URL('../..', import.meta.url));
const SUFFIX = '.map.json';
/** A map's name is its file stem: lowercase words joined by `-`. */
const NAME = /^[a-z0-9][a-z0-9-]*$/;
/** Changes to one file within this long are one change (editors write in steps). */
const SETTLE_MS = 150;

export type MapEvent =
  | { kind: 'changed'; name: string }
  | { kind: 'built'; name: string; ok: boolean; output: string };

export function mapFiles(): Plugin {
  const dir = process.env.ZEROLINE_MAPS_DIR ?? join(ROOT, 'maps-src');
  const clients = new Set<ServerResponse>();
  const send = (event: MapEvent) => {
    for (const client of clients) client.write(`data: ${JSON.stringify(event)}\n\n`);
  };
  let watcher: FSWatcher | undefined;
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  const startWatching = () => {
    if (watcher) return;
    mkdirSync(dir, { recursive: true });
    watcher = watch(dir, (_event, file) => {
      const name = file?.toString().endsWith(SUFFIX) ? file.toString().slice(0, -SUFFIX.length) : undefined;
      if (!name || !NAME.test(name)) return;
      clearTimeout(timers.get(name));
      timers.set(
        name,
        setTimeout(() => {
          timers.delete(name);
          send({ kind: 'changed', name });
        }, SETTLE_MS),
      );
    });
  };
  const builds = mapBuilds(dir, send);

  const handler =
    (build: boolean): Connect.NextHandleFunction =>
    (req, res, next) => {
      const url = new URL(req.url ?? '/', 'http://localhost');
      if (!url.pathname.startsWith('/__maps/')) return next();
      startWatching();
      const route = url.pathname.slice('/__maps/'.length);
      if (route === 'events') return events(res, clients);
      if (route === 'list' && req.method === 'GET') return void list(dir, res);
      const name = route.startsWith('file/') ? decodeURIComponent(route.slice('file/'.length)) : undefined;
      if (name === undefined || !NAME.test(name)) return reply(res, 404, `no such map: ${route}`);
      const file = join(dir, `${name}${SUFFIX}`);
      if (req.method === 'GET') return void read(file, res);
      if (req.method === 'PUT') {
        return void save(req, res, file, url.searchParams.has('new')).then((saved) => {
          if (saved && build) builds.request(name);
        });
      }
      return reply(res, 405, 'GET or PUT');
    };

  return {
    name: 'zeroline-map-files',
    configureServer(server) {
      server.middlewares.use(handler(true));
      server.httpServer?.on('close', () => watcher?.close());
    },
    configurePreviewServer(server) {
      server.middlewares.use(handler(false));
      server.httpServer?.on('close', () => watcher?.close());
    },
  };
}

function events(res: ServerResponse, clients: Set<ServerResponse>): void {
  res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache', Connection: 'keep-alive' });
  res.write(': maps\n\n');
  clients.add(res);
  res.on('close', () => clients.delete(res));
}

async function list(dir: string, res: ServerResponse): Promise<void> {
  const files = existsSync(dir) ? await readdir(dir) : [];
  const names = files
    .filter((f) => f.endsWith(SUFFIX))
    .map((f) => f.slice(0, -SUFFIX.length))
    .filter((n) => NAME.test(n))
    .sort();
  res.writeHead(200, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify(names));
}

async function read(file: string, res: ServerResponse): Promise<void> {
  try {
    const text = await readFile(file, 'utf8');
    res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(text);
  } catch {
    reply(res, 404, 'no such map');
  }
}

/** Writes beside the file and renames over it, so a reader never sees half a file. */
async function save(req: IncomingMessage, res: ServerResponse, file: string, fresh: boolean): Promise<boolean> {
  if (fresh && existsSync(file)) {
    reply(res, 409, 'a map with this name exists');
    return false;
  }
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  const text = Buffer.concat(chunks).toString('utf8');
  try {
    JSON.parse(text);
  } catch {
    reply(res, 400, 'not JSON');
    return false;
  }
  const temporary = `${file}.${process.pid}.tmp`;
  await writeFile(temporary, text, 'utf8');
  await rename(temporary, file);
  reply(res, 200, 'saved');
  return true;
}

function reply(res: ServerResponse, status: number, message: string): void {
  res.writeHead(status, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end(message);
}

/** `harness map build` on saved files, one at a time; a file saved again while it builds is
 * built once more afterwards. */
function mapBuilds(dir: string, send: (event: MapEvent) => void) {
  const waiting = new Set<string>();
  let running = false;
  const next = () => {
    const name = waiting.values().next().value;
    if (running || name === undefined) return;
    waiting.delete(name);
    running = true;
    const file = relative(ROOT, join(dir, `${name}${SUFFIX}`)).replaceAll('\\', '/');
    const child = spawn('cargo', ['run', '-q', '-p', 'harness', '--release', '--', 'map', 'build', file], { cwd: ROOT, shell: process.platform === 'win32' });
    let output = '';
    child.stdout.on('data', (d: Buffer) => (output += d.toString()));
    child.stderr.on('data', (d: Buffer) => (output += d.toString()));
    const done = (ok: boolean) => {
      running = false;
      send({ kind: 'built', name, ok, output: output.trim() });
      next();
    };
    child.on('error', (e) => {
      output += e.message;
      done(false);
    });
    child.on('close', (code) => done(code === 0));
  };
  return {
    request(name: string) {
      if (process.env.ZEROLINE_MAP_BUILD === 'off') return;
      waiting.add(name);
      next();
    },
  };
}
