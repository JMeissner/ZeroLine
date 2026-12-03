// The map editor's file access (plans M11.3a, Decision 2, and M11.3b): the routes of
// mapRoutes.ts for `editor.html`, and server-sent events that tell the open editor when a
// file changes on disk, so edits made elsewhere (by hand, by Claude) show up live:
//
//   GET /__maps/events   { kind: "changed", name }, { kind: "missionChanged", map, id } and,
//                        after a save on the dev server, { kind: "built", name, ok, output }
//
// Shipped maps (content/shipped.json) are hidden: no route reads or writes them and no event
// names them. On the dev server a save also runs `harness map build` on that file, so the
// game can play it. The preview server (the e2e tests) only reads and writes, in the
// folders mapDirs.ts takes from the environment.
import { spawn } from 'node:child_process';
import { type FSWatcher, mkdirSync, watch } from 'node:fs';
import type { ServerResponse } from 'node:http';
import { join, relative } from 'node:path';
import type { Connect, Plugin } from 'vite';
import { HttpError, isShipped, type MapDirs, mapDirs, NAME, ROOT, SUFFIX } from './mapDirs.ts';
import { reply, route } from './mapRoutes.ts';

/** Changes to one file within this long are one change (editors write in steps). */
const SETTLE_MS = 150;

export type MapEvent =
  | { kind: 'changed'; name: string }
  | { kind: 'missionChanged'; map: string; id: string }
  | { kind: 'built'; name: string; ok: boolean; output: string };

export function mapFiles(): Plugin {
  const dirs = mapDirs();
  const clients = new Set<ServerResponse>();
  const send = (event: MapEvent) => {
    for (const client of clients) client.write(`data: ${JSON.stringify(event)}\n\n`);
  };
  const watchers: FSWatcher[] = [];
  const startWatching = () => {
    if (watchers.length > 0) return;
    for (const dir of [dirs.maps, dirs.missions]) mkdirSync(dir, { recursive: true });
    const settle = settled(send);
    watchers.push(
      watch(dirs.maps, (_event, file) => {
        const name = file?.toString().endsWith(SUFFIX) ? file.toString().slice(0, -SUFFIX.length) : undefined;
        if (name && NAME.test(name) && !isShipped(dirs, name)) settle(`map:${name}`, { kind: 'changed', name });
      }),
      watch(dirs.missions, { recursive: true }, (_event, file) => {
        const [map, rest, more] = (file?.toString() ?? '').split(/[\\/]/);
        const id = rest?.endsWith('.json') ? rest.slice(0, -'.json'.length) : undefined;
        if (!map || !id || more !== undefined || !NAME.test(map) || !NAME.test(id) || isShipped(dirs, map)) return;
        settle(`mission:${map}/${id}`, { kind: 'missionChanged', map, id });
      }),
    );
  };
  const builds = mapBuilds(dirs, send);

  const handler =
    (build: boolean): Connect.NextHandleFunction =>
    (req, res, next) => {
      const url = new URL(req.url ?? '/', 'http://localhost');
      if (!url.pathname.startsWith('/__maps/')) return next();
      startWatching();
      if (url.pathname === '/__maps/events') return events(res, clients);
      route(dirs, req, res, url)
        .then((done) => {
          if (done === undefined) reply(res, 404, `no such route: ${url.pathname}`);
          else if (done.kind === 'saved') builds.request(done.name, build);
        })
        .catch((e: unknown) => {
          if (res.headersSent) return;
          if (e instanceof HttpError) reply(res, e.status, e.message);
          else reply(res, 500, e instanceof Error ? e.message : String(e));
        });
    };

  const close = () => {
    for (const w of watchers) w.close();
  };
  return {
    name: 'zeroline-map-files',
    configureServer(server) {
      server.middlewares.use(handler(true));
      server.httpServer?.on('close', close);
    },
    configurePreviewServer(server) {
      server.middlewares.use(handler(false));
      server.httpServer?.on('close', close);
    },
  };
}

/** Sends an event once its file has been quiet for `SETTLE_MS`. */
function settled(send: (event: MapEvent) => void) {
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  return (key: string, event: MapEvent) => {
    clearTimeout(timers.get(key));
    timers.set(
      key,
      setTimeout(() => {
        timers.delete(key);
        send(event);
      }, SETTLE_MS),
    );
  };
}

function events(res: ServerResponse, clients: Set<ServerResponse>): void {
  res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache', Connection: 'keep-alive' });
  res.write(': maps\n\n');
  clients.add(res);
  res.on('close', () => clients.delete(res));
}

/** `harness map build` on saved files, one at a time; a file saved again while it builds is
 * built once more afterwards. */
function mapBuilds(dirs: MapDirs, send: (event: MapEvent) => void) {
  const waiting = new Set<string>();
  let running = false;
  const next = () => {
    const name = waiting.values().next().value;
    if (running || name === undefined) return;
    waiting.delete(name);
    running = true;
    const path = (p: string) => relative(ROOT, p).replaceAll('\\', '/');
    const file = path(join(dirs.maps, `${name}${SUFFIX}`));
    const out = path(join(dirs.built, `${name}.json`));
    const args = ['run', '-q', '-p', 'harness', '--release', '--', 'map', 'build', file, '--out', out];
    const child = spawn('cargo', args, { cwd: ROOT, shell: process.platform === 'win32' });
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
    /** Builds `name`; with builds off (the preview server), says so at once, so Test play
     * still opens the game on what was built before. */
    request(name: string, build: boolean) {
      if (!build || process.env.ZEROLINE_MAP_BUILD === 'off') {
        send({ kind: 'built', name, ok: true, output: 'Not built: builds are off on this server' });
        return;
      }
      waiting.add(name);
      next();
    },
  };
}
