// Wires the client together: simulation → battlefield + store → UI, and UI → simulation.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import wanderSetup from '../../../content/debug/wander.json';
import type { MapDef, Setup } from '../bridge/protocol';
import { WorkerSimClient } from '../bridge/WorkerSimClient';
import { Renderer } from '../render/Renderer';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { connectSim } from './connectSim';

const SEED = 42n;
const SETUP: Setup = wanderSetup;
/** How often the frame rate is copied into the store. */
const FPS_SAMPLE_MS = 500;

export async function start(): Promise<void> {
  const battlefield = requireElement('battlefield');
  const ui = requireElement('ui');

  const sim = new WorkerSimClient();
  createRoot(ui).render(createElement(App, { onSpeed: (speed) => sim.setSpeed(speed) }));

  const { setSim, setFps, setZoom } = useViewModel.getState();
  const [map, renderer] = await Promise.all([loadMap(), Renderer.mount(battlefield, { onZoom: setZoom })]);
  connectSim(sim, map, setSim, renderer);
  sim.start(map, SETUP, SEED);

  setInterval(() => setFps(renderer.fps()), FPS_SAMPLE_MS);
}

/** River town, in its own chunk (it's about 130 KB). A cast, not a check: TS widens JSON
 * strings, so `"water"` can't be matched against the `Terrain` union at compile time. The
 * sim validates every map it gets. */
async function loadMap(): Promise<MapDef> {
  const { default: map } = await import('../../../content/maps/river-town.json');
  return map as MapDef;
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in index.html`);
  return element;
}
