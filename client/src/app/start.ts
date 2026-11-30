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
import riverHold from '../../../content/debug/river-hold.json';
import riverHoldQuiet from '../../../content/debug/river-hold-quiet.json';
import riverWire from '../../../content/debug/river-wire.json';
import riverTown from '../../../content/missions/river-town.json';
import riverTownBridges from '../../../content/missions/river-town-bridges.json';
import movement from '../../../content/movement.json';
import orders from '../../../content/orders.json';
import structures from '../../../content/structures.json';
import territory from '../../../content/territory.json';
import doctrines from '../../../content/doctrines.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import { type ContentDef, type MapDef, type MissionSetup, PLAYER } from '../bridge/protocol';
import { missionCard } from './briefingText';
import { Flow } from './flow';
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
/** The missions by id. The list shows `LISTED`; `?mission=<id>` opens any of them: a
 * mission with an objective at its briefing, a debug battle (`river-crossing`,
 * `river-battle`, `river-breach`: both sides placed) straight away. `river-hold`,
 * `river-hold-quiet` and `river-wire` are short missions for the e2e tests. Casts, like the
 * content. */
const MISSIONS = {
  'river-town': riverTown,
  'river-town-bridges': riverTownBridges,
  'river-crossing': riverCrossing,
  'river-battle': riverBattle,
  'river-breach': riverBreach,
  'river-hold': riverHold,
  'river-hold-quiet': riverHoldQuiet,
  'river-wire': riverWire,
} as unknown as Record<string, MissionSetup>;
const LISTED = ['river-town', 'river-town-bridges'];
/** The battle behind the mission list, before one is chosen. */
const FIRST = 'river-town';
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
  const parts: { host?: ToolHost; renderer?: Renderer } = {};
  const view = useViewModel.getState();
  view.setMissions(LISTED.flatMap((id) => (MISSIONS[id] ? [missionCard(id, MISSIONS[id])] : [])));
  const flow = new Flow({
    sim,
    view,
    missions: MISSIONS,
    onReset: () => {
      parts.host?.reset();
      parts.renderer?.setResult(undefined);
    },
  });
  createRoot(ui).render(
    createElement(App, {
      onSpeed: (speed) => sim.setSpeed(speed),
      onTool: (tool) => parts.host?.choose(tool),
      onView: (view) => {
        sim.setView(view);
        useViewModel.getState().setView(view);
      },
      onStart: () => sim.send([{ player: PLAYER, order: { kind: 'startAssault' } }]),
      onChoose: (mission) => flow.choose(mission),
      onToPrep: () => flow.toPrep(),
      onRetry: () => flow.retry(),
      onMissions: () => flow.toMissions(),
      onBlow: (bridge) => sim.send([{ player: PLAYER, order: { kind: 'blow', bridge } }]),
    }),
  );

  const [map, renderer] = await Promise.all([loadMap(), Renderer.mount(battlefield, { onZoom: view.setZoom })]);
  const host = new ToolHost(sim, map, view, renderer);
  parts.host = host;
  parts.renderer = renderer;
  connectSim(sim, map, view, renderer, (snapshot, catalog) => host.update(snapshot, catalog), {
    onDefense: (defense) => flow.defenseReported(defense),
    onResolved: (result) => {
      renderer.setResult(result);
      flow.resolved();
    },
  });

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
    if (at) host.pointerMove(at, { shift: event.shiftKey });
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

  const named = missionFromUrl();
  const first = MISSIONS[named ?? FIRST] ?? (riverTown as unknown as MissionSetup);
  sim.start(CONTENT, map, first, SEED);
  flow.open(named);
  setInterval(() => view.setFps(renderer.fps()), FPS_SAMPLE_MS);
}

/** The mission the URL names (`?mission=…`), if it's one of `MISSIONS`. */
function missionFromUrl(): string | undefined {
  const name = new URLSearchParams(window.location.search).get('mission') ?? undefined;
  return name !== undefined && name in MISSIONS ? name : undefined;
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
