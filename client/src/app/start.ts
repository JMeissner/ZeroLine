// Wires the client together: simulation → battlefield + store → UI, UI → simulation, and
// pointer input → tools → commands.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import abilities from '../../../content/abilities.json';
import behavior from '../../../content/behavior.json';
import combat from '../../../content/combat.json';
import riverBattle from '../../../content/debug/river-battle.json';
import riverBreach from '../../../content/debug/river-breach.json';
import riverCrossing from '../../../content/debug/river-crossing.json';
import riverTown from '../../../content/missions/river-town.json';
import movement from '../../../content/movement.json';
import orders from '../../../content/orders.json';
import structures from '../../../content/structures.json';
import territory from '../../../content/territory.json';
import doctrines from '../../../content/doctrines.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import { type ContentDef, type MapDef, type MissionSetup, PLAYER } from '../bridge/protocol';
import { WorkerSimClient } from '../bridge/WorkerSimClient';
import { Renderer } from '../render/Renderer';
import { useViewModel } from '../state/store';
import { App } from '../ui/App';
import { connectSim } from './connectSim';
import { ToolHost } from './ToolHost';

const SEED = 42n;
/** Casts, not checks: TS widens JSON strings, so `"impassable"` or `"attacker"` can't be
 * matched against their unions at compile time. The sim validates everything it gets. */
const CONTENT = { units, weapons, movement, combat, behavior, structures, orders, territory, doctrines, abilities } as ContentDef;
/** River town in prep by default; `?mission=river-crossing`, `?mission=river-battle` or
 * `?mission=river-breach` starts a debug battle, both sides placed (the breach with waves
 * over North bridge). */
const MISSIONS: Record<string, unknown> = {
  'river-town': riverTown,
  'river-crossing': riverCrossing,
  'river-battle': riverBattle,
  'river-breach': riverBreach,
};
/** How often the frame rate is copied into the store. */
const FPS_SAMPLE_MS = 500;
const LEFT = 0;
const RIGHT = 2;
/** Keys the active tool gets (`1`–`9`: the abilities, in the assault). */
const TOOL_KEYS = new Set(['Escape', 'r', 'R', 'Delete', 'Backspace', '1', '2', '3', '4', '5', '6', '7', '8', '9']);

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
      onStart: () => sim.send([{ player: PLAYER, order: { kind: 'startAssault' } }]),
    }),
  );

  const view = useViewModel.getState();
  const [map, renderer] = await Promise.all([loadMap(), Renderer.mount(battlefield, { onZoom: view.setZoom })]);
  const host = new ToolHost(sim, map, view, renderer);
  tools.host = host;
  connectSim(sim, map, view, renderer, (snapshot, catalog) => host.update(snapshot, catalog));

  // The left button belongs to the active tool; right/middle-drag, wheel and keys to the
  // camera (a right click also puts an ability tool away). Moves go to the tool too, for
  // drags, a structure's footprint and an ability's circle.
  const worldAt = (event: PointerEvent) => {
    const rect = battlefield.getBoundingClientRect();
    return renderer.screenToWorld({ x: event.clientX - rect.left, y: event.clientY - rect.top });
  };
  battlefield.addEventListener('pointerdown', (event) => {
    if (event.button === RIGHT) host.rightClick();
    if (event.button !== LEFT) return;
    const at = worldAt(event);
    if (at) host.pointerDown(at, { shift: event.shiftKey });
  });
  battlefield.addEventListener('pointermove', (event) => {
    const at = worldAt(event);
    if (at) host.pointerMove(at);
  });
  window.addEventListener('pointerup', (event) => {
    if (event.button !== LEFT) return;
    const at = worldAt(event);
    if (at) host.pointerUp(at);
  });
  window.addEventListener('keydown', (event) => {
    if (!TOOL_KEYS.has(event.key) || event.target instanceof HTMLInputElement) return;
    host.key(event.key);
  });

  sim.start(CONTENT, map, missionFromUrl(), SEED);
  setInterval(() => view.setFps(renderer.fps()), FPS_SAMPLE_MS);
}

/** The mission the URL names (`?mission=…`), River town by default. A cast, like the
 * content above. */
function missionFromUrl(): MissionSetup {
  const name = new URLSearchParams(window.location.search).get('mission') ?? 'river-town';
  return (MISSIONS[name] ?? riverTown) as MissionSetup;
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
