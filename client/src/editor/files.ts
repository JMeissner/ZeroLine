// The map editor's files on the dev or preview server (client/vite/mapRoutes.ts): maps,
// their tracing images and missions; Save as, rename and delete; and hearing when a file
// changes on disk or has been built for the game. Shipped maps never show up here.

export type MapEvent =
  | { kind: 'changed'; name: string }
  | { kind: 'missionChanged'; map: string; id: string }
  | { kind: 'built'; name: string; ok: boolean; output: string };

import type { MapEntry, MissionEntry } from './doc/entries';

export type { MapEntry, MissionEntry };

const BASE = './__maps';
const path = (...parts: string[]) => `${BASE}/${parts.map(encodeURIComponent).join('/')}`;

async function ok(res: Response, what: string): Promise<Response> {
  if (!res.ok) throw new Error(`can't ${what}: ${await res.text()}`);
  return res;
}

export async function listMaps(): Promise<MapEntry[]> {
  const res = await fetch(`${BASE}/list`, { cache: 'no-store' });
  if (!res.ok) throw new Error(`can't list maps: ${res.status} (the editor needs the dev server: npm run editor)`);
  return (await res.json()) as MapEntry[];
}

export async function readMap(name: string): Promise<string> {
  return (await ok(await fetch(path('file', name), { cache: 'no-store' }), `read ${name}`)).text();
}

/** Writes the file; `fresh` refuses to replace one that exists. */
export async function writeMap(name: string, text: string, fresh = false): Promise<void> {
  await ok(await fetch(`${path('file', name)}${fresh ? '?new' : ''}`, { method: 'PUT', body: text }), `save ${name}`);
}

/** A copy called `to`, with its tracing images and (`missions`) its missions. */
export async function copyMap(from: string, to: string, missions: boolean): Promise<void> {
  await ok(await fetch(`${path('copy', from)}?to=${encodeURIComponent(to)}${missions ? '&missions' : ''}`, { method: 'POST' }), `copy ${from}`);
}

export async function renameMap(from: string, to: string): Promise<void> {
  await ok(await fetch(`${path('rename', from)}?to=${encodeURIComponent(to)}`, { method: 'POST' }), `rename ${from}`);
}

/** Removes the map, its built files, tracing images and missions. */
export async function deleteMap(name: string): Promise<void> {
  await ok(await fetch(path('file', name), { method: 'DELETE' }), `delete ${name}`);
}

/** The built picture of a map (for the Open dialog), if it's been built. */
export function mapPictureUrl(name: string, modified: number): string {
  return `${path('svg', name)}?v=${Math.round(modified)}`;
}

export async function readTemplates(map: string): Promise<string> {
  return (await ok(await fetch(path('templates', map), { cache: 'no-store' }), 'read the templates')).text();
}

export async function writeTemplates(map: string, text: string): Promise<void> {
  await ok(await fetch(path('templates', map), { method: 'PUT', body: text }), 'save the templates');
}

export function templateUrl(map: string, file: string): string {
  return path('templates', map, file);
}

export async function writeTemplateImage(map: string, file: string, data: Blob): Promise<void> {
  await ok(await fetch(path('templates', map, file), { method: 'PUT', body: data }), `save ${file}`);
}

export async function deleteTemplateImage(map: string, file: string): Promise<void> {
  await ok(await fetch(path('templates', map, file), { method: 'DELETE' }), `delete ${file}`);
}

export async function listMissions(map: string): Promise<MissionEntry[]> {
  return (await (await ok(await fetch(path('missions', map), { cache: 'no-store' }), 'list the missions')).json()) as MissionEntry[];
}

export async function readMission(map: string, id: string): Promise<string> {
  return (await ok(await fetch(path('mission', map, id), { cache: 'no-store' }), `read ${id}`)).text();
}

export async function writeMission(map: string, id: string, text: string, fresh = false): Promise<void> {
  await ok(await fetch(`${path('mission', map, id)}${fresh ? '?new' : ''}`, { method: 'PUT', body: text }), `save ${id}`);
}

export async function deleteMission(map: string, id: string): Promise<void> {
  await ok(await fetch(path('mission', map, id), { method: 'DELETE' }), `delete ${id}`);
}

export function mapEvents(onEvent: (event: MapEvent) => void): () => void {
  const source = new EventSource(`${BASE}/events`);
  source.onmessage = (e: MessageEvent<string>) => onEvent(JSON.parse(e.data) as MapEvent);
  return () => source.close();
}
