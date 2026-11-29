// Sim host. M0: load sim.wasm, step a fixed number of ticks, report the status.
// M1 replaces this with the fixed 20 Hz tick loop and speed control.
import init, { SimHandle } from '../generated/sim-wasm/sim_wasm';
import type { FromWorker, ToWorker } from '../bridge/protocol';

const WARMUP_TICKS = 100;

function post(message: FromWorker): void {
  self.postMessage(message);
}

self.onmessage = async (event: MessageEvent<ToWorker>) => {
  const message = event.data;
  switch (message.kind) {
    case 'init': {
      try {
        await init();
        const sim = new SimHandle(message.seed);
        for (let i = 0; i < WARMUP_TICKS; i++) sim.step();
        post({ kind: 'ready', status: sim.status() });
        sim.free();
      } catch (error) {
        post({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
      }
      break;
    }
  }
};
