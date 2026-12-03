// Map compiler host for the editor: loads map.wasm and the style, then compiles each source
// it's sent and posts the result back with the source's number. The game never starts it.
import type { FromMapCompiler, ToMapCompiler } from '../bridge/MapCompileClient';
import init, { MapCompiler } from '../generated/map-wasm/map_wasm';

let compiler: Promise<MapCompiler> | undefined;

const post = (message: FromMapCompiler) => self.postMessage(message);

self.onmessage = async (event: MessageEvent<ToMapCompiler>) => {
  const message = event.data;
  if (message.kind === 'init') {
    compiler = init().then(() => new MapCompiler(message.style, message.movement));
    return;
  }
  try {
    if (!compiler) throw new Error('the map compiler has no style yet');
    const c = await compiler;
    const start = performance.now();
    const result = c.compile(message.source);
    post({ kind: 'compiled', id: message.id, result, ms: performance.now() - start });
  } catch (e) {
    post({ kind: 'failed', id: message.id, message: e instanceof Error ? e.message : String(e) });
  }
};
