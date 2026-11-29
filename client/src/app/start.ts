// Wires the client together: simulation → battlefield + store → UI, and UI → simulation.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import wanderSetup from '../../../content/debug/wander.json';
import type { Setup } from '../bridge/protocol';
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

  const renderer = await Renderer.mount(battlefield, SETUP.bounds);
  const { setSim, setFps } = useViewModel.getState();
  connectSim(sim, setSim, renderer);
  sim.start(SETUP, SEED);

  setInterval(() => setFps(renderer.fps()), FPS_SAMPLE_MS);
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in index.html`);
  return element;
}
