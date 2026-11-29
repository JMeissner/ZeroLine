// Messages between the main thread and the sim worker.
import type { SimStatus } from '../generated/sim-wasm/sim_wasm';

export type { SimStatus };

export type ToWorker = { kind: 'init'; seed: bigint };

export type FromWorker = { kind: 'ready'; status: SimStatus } | { kind: 'error'; message: string };
