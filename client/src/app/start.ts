// Wires the client together: simulation → battlefield + store → UI, UI → simulation, and
// clicks → tools → commands.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import behavior from '../../../content/behavior.json';
import combat from '../../../content/combat.json';
import riverCrossing from '../../../content/debug/river-crossing.json';
import movement from '../../../content/movement.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import type { ContentDef, MapDef, Setup } from '../bridge/protocol';
import { WorkerSimClient } from '../bridge/WorkerSimClient';
import { Renderer } from '../render/Renderer';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { connectSim } from './connectSim';
import { ToolHost } from './ToolHost';

const SEED = 42n;
/** Casts, not checks: TS widens JSON strings, so `"impassable"` or `"attacker"` can't be
 * matched against their unions at compile time. The sim validates everything it gets. */
const CONTENT = { units, weapons, movement, combat, behavior } as ContentDef;
const SETUP = riverCrossing as Setup;
/** How often the frame rate is copied into the store. */
const FPS_SAMPLE_MS = 500;
const LEFT = 0;

export async function start(): Promise<void> {
  const battlefield = requireElement('battlefield');
  const ui = requireElement('ui');

  const sim = new WorkerSimClient();
  // The UI shows "loading" before the map and the renderer are ready; the tools come then.
  const tools: { host?: ToolHost } = {};
  createRoot(ui).render(
    createElement(App, {
      onSpeed: (speed) => sim.setSpeed(speed),
      onTool: (tool) => tools.host?.choose(tool),
      onView: (view) => {
        sim.setView(view);
        useViewModel.getState().setView(view);
      },
    }),
  );

  const view = useViewModel.getState();
  const [map, renderer] = await Promise.all([loadMap(), Renderer.mount(battlefield, { onZoom: view.setZoom })]);
  const host = new ToolHost(sim, map, view, renderer);
  tools.host = host;
  connectSim(sim, map, view, renderer, (snapshot, catalog) => host.update(snapshot, catalog));

  // Left-click belongs to the active tool; right/middle-drag, wheel and keys to the camera.
  battlefield.addEventListener('pointerdown', (event) => {
    if (event.button !== LEFT) return;
    const rect = battlefield.getBoundingClientRect();
    const at = renderer.screenToWorld({ x: event.clientX - rect.left, y: event.clientY - rect.top });
    if (at) host.pointerDown(at, { shift: event.shiftKey });
  });
  window.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') host.key(event.key);
  });

  sim.start(CONTENT, map, SETUP, SEED);
  setInterval(() => view.setFps(renderer.fps()), FPS_SAMPLE_MS);
}

/** River town, in its own chunk (it's about 130 KB). A cast, like the content above. */
async function loadMap(): Promise<MapDef> {
  const { default: map } = await import('../../../content/maps/river-town.json');
  return map as MapDef;
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in index.html`);
  return element;
}
