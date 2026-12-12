// The map editor's file routes on a scratch folder: shipped maps hidden and refused, and
// Save as, rename and delete taking everything that belongs to a map along.
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeEach, describe, expect, it } from 'vitest';
import { HttpError, type MapDirs } from './mapDirs.ts';
import { retitled } from './mapMoves.ts';
import { reply, route } from './mapRoutes.ts';

let root = '';
let dirs: MapDirs;
let server: Server;
let base = '';

const SOURCE = (name: string) => `{\n  "format": 1,\n  "name": "${name}",\n  "cellSize": 2,\n  "size": { "width": 20, "height": 20 }\n}\n`;

beforeEach(async () => {
  root = mkdtempSync(join(tmpdir(), 'zeroline-map-files-'));
  dirs = { maps: join(root, 'maps'), missions: join(root, 'missions'), built: join(root, 'built'), shipped: ['river-town'] };
  for (const d of [dirs.maps, dirs.missions, dirs.built]) mkdirSync(d, { recursive: true });
  writeFileSync(join(dirs.maps, 'river-town.map.json'), SOURCE('River town'));
  writeFileSync(join(dirs.maps, 'mine.map.json'), SOURCE('Mine'));
  mkdirSync(join(dirs.missions, 'mine'));
  writeFileSync(join(dirs.missions, 'mine', 'hold.json'), '{ "briefing": { "name": "Hold it", "text": "" } }');
  writeFileSync(join(dirs.missions, 'mine', 'hold.example.json'), '{}');
  mkdirSync(join(dirs.maps, 'templates', 'mine'), { recursive: true });
  writeFileSync(join(dirs.maps, 'templates', 'mine', 'templates.json'), '{ "templates": [] }');
  for (const ext of ['.json', '.drawing.json', '.svg']) writeFileSync(join(dirs.built, `mine${ext}`), 'x');
  server?.close();
  server = createServer((req, res) => {
    const url = new URL(req.url ?? '/', 'http://localhost');
    route(dirs, req, res, url)
      .then((done) => done ?? reply(res, 404, 'no route'))
      .catch((e: unknown) => reply(res, e instanceof HttpError ? e.status : 500, String(e)));
  });
  await new Promise<void>((resolve) => server.listen(0, resolve));
  base = `http://localhost:${(server.address() as AddressInfo).port}/__maps`;
});

afterAll(() => {
  server?.close();
  rmSync(root, { recursive: true, force: true });
});

const call = (path: string, method = 'GET', body?: string | Uint8Array) =>
  fetch(`${base}/${path}`, { method, ...(body === undefined ? {} : { body: body as BodyInit }) });

describe('shipped maps', () => {
  it('are left out of the list, which counts missions', async () => {
    const list = (await (await call('list')).json()) as { name: string; missions: number }[];
    expect(list.map((m) => [m.name, m.missions])).toEqual([['mine', 1]]);
  });

  it('are refused for reading, writing, new files, templates, missions and moves', async () => {
    expect((await call('file/river-town')).status).toBe(403);
    expect((await call('file/river-town', 'PUT', SOURCE('x'))).status).toBe(403);
    expect((await call('file/river-town?new', 'PUT', SOURCE('x'))).status).toBe(403);
    expect((await call('templates/river-town')).status).toBe(403);
    expect((await call('missions/river-town')).status).toBe(403);
    expect((await call('copy/mine?to=river-town', 'POST')).status).toBe(403);
    expect((await call('rename/river-town?to=other', 'POST')).status).toBe(403);
    expect((await call('file/river-town', 'DELETE')).status).toBe(403);
    expect(readFileSync(join(dirs.maps, 'river-town.map.json'), 'utf8')).toBe(SOURCE('River town'));
  });
});

describe('map files', () => {
  it('saves a file that is being read just then', async () => {
    const reader = openSync(join(dirs.maps, 'mine.map.json'), 'r');
    setTimeout(() => closeSync(reader), 80);
    expect((await call('file/mine', 'PUT', SOURCE('Saved'))).status).toBe(200);
    expect(readFileSync(join(dirs.maps, 'mine.map.json'), 'utf8')).toBe(SOURCE('Saved'));
  });

  it('writes a new map but never over one', async () => {
    expect((await call('file/fresh?new', 'PUT', SOURCE('Fresh'))).status).toBe(200);
    expect((await call('file/fresh?new', 'PUT', SOURCE('Fresh'))).status).toBe(409);
    expect((await call('file/fresh', 'PUT', 'not json')).status).toBe(400);
    expect(await (await call('file/fresh')).text()).toBe(SOURCE('Fresh'));
  });

  it('copies a map with its templates, and its missions when asked, titled after the new name', async () => {
    expect((await call('copy/mine?to=mine-2', 'POST')).status).toBe(200);
    expect(readFileSync(join(dirs.maps, 'mine-2.map.json'), 'utf8')).toBe(SOURCE('Mine 2'));
    expect(existsSync(join(dirs.maps, 'templates', 'mine-2', 'templates.json'))).toBe(true);
    expect(existsSync(join(dirs.missions, 'mine-2'))).toBe(false);
    expect((await call('copy/mine?to=mine-3&missions', 'POST')).status).toBe(200);
    expect(existsSync(join(dirs.missions, 'mine-3', 'hold.json'))).toBe(true);
    expect((await call('copy/mine?to=mine-2', 'POST')).status).toBe(409);
  });

  it('renames a map with everything it has, and drops its built files', async () => {
    expect((await call('rename/mine?to=valley', 'POST')).status).toBe(200);
    expect(existsSync(join(dirs.maps, 'mine.map.json'))).toBe(false);
    expect(existsSync(join(dirs.maps, 'valley.map.json'))).toBe(true);
    expect(existsSync(join(dirs.maps, 'templates', 'valley', 'templates.json'))).toBe(true);
    expect(existsSync(join(dirs.missions, 'valley', 'hold.json'))).toBe(true);
    expect(existsSync(join(dirs.built, 'mine.svg'))).toBe(false);
  });

  it('deletes a map and everything it has', async () => {
    expect((await call('file/mine', 'DELETE')).status).toBe(200);
    for (const gone of [join(dirs.maps, 'mine.map.json'), join(dirs.maps, 'templates', 'mine'), join(dirs.missions, 'mine'), join(dirs.built, 'mine.json')]) {
      expect(existsSync(gone)).toBe(false);
    }
  });
});

describe('templates and missions', () => {
  it('keeps the sidecar and its images, by checked names', async () => {
    expect(await (await call('templates/fresh')).json()).toEqual({ templates: [] });
    expect((await call('templates/mine/photo.png', 'PUT', new Uint8Array([1, 2, 3]))).status).toBe(200);
    expect(Buffer.from(await (await call('templates/mine/photo.png')).arrayBuffer())).toEqual(Buffer.from([1, 2, 3]));
    expect((await call('templates/mine/..%2Fevil.png', 'PUT', 'x')).status).toBe(400);
    expect((await call('templates/mine/photo.png', 'DELETE')).status).toBe(200);
    expect((await call('templates/mine/photo.png')).status).toBe(404);
  });

  it('lists, writes and deletes a map’s missions', async () => {
    expect(await (await call('missions/mine')).json()).toMatchObject([{ id: 'hold', name: 'Hold it' }]);
    expect((await call('mission/mine/hold?new', 'PUT', '{}')).status).toBe(409);
    expect((await call('mission/mine/push', 'PUT', '{}')).status).toBe(200);
    expect((await call('mission/mine/hold', 'DELETE')).status).toBe(200);
    expect(existsSync(join(dirs.missions, 'mine', 'hold.example.json'))).toBe(false);
    expect(((await (await call('missions/mine')).json()) as { id: string }[]).map((m) => m.id)).toEqual(['push']);
  });
});

it('retitles a source without touching its layout', () => {
  expect(retitled(SOURCE('Mine'), 'Mine 2')).toBe(SOURCE('Mine 2'));
  expect(retitled('{"format":1,"areas":[{"id":"a","name":"Wood"}],"name":"M"}', 'N')).toContain('"name": "N"');
});
