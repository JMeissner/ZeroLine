// The map files on the dev or preview server (client/vite/mapFiles.ts): list, read, write,
// and hear when one changes on disk or has been built for the game.

export type MapEvent = { kind: 'changed'; name: string } | { kind: 'built'; name: string; ok: boolean; output: string };

const BASE = './__maps';

export async function listMaps(): Promise<string[]> {
  const res = await fetch(`${BASE}/list`);
  if (!res.ok) throw new Error(`can't list maps: ${res.status} (the editor needs the dev server: npm run editor)`);
  return (await res.json()) as string[];
}

export async function readMap(name: string): Promise<string> {
  const res = await fetch(`${BASE}/file/${encodeURIComponent(name)}`, { cache: 'no-store' });
  if (!res.ok) throw new Error(`can't read ${name}: ${await res.text()}`);
  return res.text();
}

/** Writes the file; `fresh` refuses to replace one that exists. */
export async function writeMap(name: string, text: string, fresh = false): Promise<void> {
  const res = await fetch(`${BASE}/file/${encodeURIComponent(name)}${fresh ? '?new' : ''}`, { method: 'PUT', body: text });
  if (!res.ok) throw new Error(`can't save ${name}: ${await res.text()}`);
}

export function mapEvents(onEvent: (event: MapEvent) => void): () => void {
  const source = new EventSource(`${BASE}/events`);
  source.onmessage = (e: MessageEvent<string>) => onEvent(JSON.parse(e.data) as MapEvent);
  return () => source.close();
}
