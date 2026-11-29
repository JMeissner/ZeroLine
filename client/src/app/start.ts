// Wires the client together: simulation → store → UI, and the battlefield renderer.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { WorkerSimClient } from '../bridge/WorkerSimClient';
import { Renderer } from '../render/Renderer';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { connectSim } from './connectSim';

const SEED = 42n;

export async function start(): Promise<void> {
  const battlefield = requireElement('battlefield');
  const ui = requireElement('ui');

  createRoot(ui).render(createElement(App));

  const sim = new WorkerSimClient();
  connectSim(sim, useViewModel.getState().setSim);
  sim.start(SEED);

  await Renderer.mount(battlefield);
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in index.html`);
  return element;
}
