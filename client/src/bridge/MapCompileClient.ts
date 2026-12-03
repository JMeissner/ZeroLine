// Compiles map sources in a worker (worker/mapCompile.worker.ts) for the editor. A compile
// can take most of a second, so at most one runs: a source sent while one is running waits,
// and a newer one replaces it. Only the newest result matters.
import type { CompiledMap, MapSource } from './mapSource';

export type ToMapCompiler = { kind: 'init'; style: string; movement: string } | { kind: 'compile'; id: number; source: MapSource };

export type FromMapCompiler =
  | { kind: 'compiled'; id: number; result: CompiledMap; ms: number }
  | { kind: 'failed'; id: number; message: string };

/** What a compile gave: the source it was for, and the result or why there's none. */
export type Compiled =
  | { kind: 'compiled'; source: MapSource; result: CompiledMap; ms: number }
  | { kind: 'failed'; source: MapSource; message: string };

export class MapCompileClient {
  private readonly worker = new Worker(new URL('../worker/mapCompile.worker.ts', import.meta.url), { type: 'module' });
  private nextId = 1;
  private running: { id: number; source: MapSource } | undefined;
  private waiting: MapSource | undefined;

  constructor(
    style: string,
    movement: string,
    private readonly onCompiled: (compiled: Compiled) => void,
  ) {
    this.worker.onmessage = (event: MessageEvent<FromMapCompiler>) => this.receive(event.data);
    this.post({ kind: 'init', style, movement });
  }

  compile(source: MapSource): void {
    if (this.running) this.waiting = source;
    else this.start(source);
  }

  dispose(): void {
    this.worker.terminate();
  }

  private start(source: MapSource): void {
    const id = this.nextId++;
    this.running = { id, source };
    this.post({ kind: 'compile', id, source });
  }

  private receive(message: FromMapCompiler): void {
    const running = this.running;
    if (!running || running.id !== message.id) return;
    this.running = undefined;
    const waiting = this.waiting;
    this.waiting = undefined;
    if (waiting) this.start(waiting);
    // A result already overtaken by a newer source is still shown until that one is done:
    // it's closer than nothing.
    this.onCompiled(
      message.kind === 'compiled'
        ? { kind: 'compiled', source: running.source, result: message.result, ms: message.ms }
        : { kind: 'failed', source: running.source, message: message.message },
    );
  }

  private post(message: ToMapCompiler): void {
    this.worker.postMessage(message);
  }
}
