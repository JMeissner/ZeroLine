// Wires the client together: simulation → battlefield + store → UI, UI → simulation, keys →
// the key map → actions, and pointer input → tools → commands. In the tutorial (plan M12)
// every command goes through its gate first, and a locked card refuses keys and clicks.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import abilities from '../../../content/abilities.json';
import air from '../../../content/air.json';
import behavior from '../../../content/behavior.json';
import combat from '../../../content/combat.json';
import mapStyle from '../../../content/map-style.json';
import riverAir from '../../../content/debug/river-air.json';
import riverBattle from '../../../content/debug/river-battle.json';
import riverBreach from '../../../content/debug/river-breach.json';
import riverCrossing from '../../../content/debug/river-crossing.json';
import riverTownAir from '../../../content/debug/river-town-air.json';
import riverTownAirDefense from '../../../content/debug/river-town-air.defense.json';
import riverTownEndless from '../../../content/debug/river-town-endless.json';
import riverHelicopters from '../../../content/debug/river-helicopters.json';
import riverHold from '../../../content/debug/river-hold.json';
import riverHoldQuiet from '../../../content/debug/river-hold-quiet.json';
import riverWire from '../../../content/debug/river-wire.json';
import starterTemplate from '../../../content/missions/starter.json';
import menuJson from '../../../content/menu.json';
import riverTown from '../../../content/missions/river-town.json';
import riverTownBridges from '../../../content/missions/river-town-bridges.json';
import riverTownTutorial from '../../../content/missions/river-town-tutorial.json';
import tutorialJson from '../../../content/tutorial.json';
import movement from '../../../content/movement.json';
import orders from '../../../content/orders.json';
import structures from '../../../content/structures.json';
import territory from '../../../content/territory.json';
import doctrines from '../../../content/doctrines.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import { decodeSectors } from '../bridge/mapGrid';
import type { Drawing } from '../bridge/mapSource';
import { starter, type StarterTemplate } from '../bridge/starter';
import { type ClockSpeed, type Command, type ContentDef, type Defense, type MapDef, type MissionSetup, PLAYER, SPEEDS, type Speed } from '../bridge/protocol';
import { WorkerSimClient } from '../bridge/WorkerSimClient';
import { loadMapFont } from '../render/ground/font';
import type { MapLook } from '../render/ground/look';
import { Renderer } from '../render/Renderer';
import { canRecruit, type MapPicture, type Settings, useViewModel, type YourMap } from '../state/store';
import { App, type UiActions } from '../ui/App';
import { approaches } from './approaches';
import { missionCard, setupObjectiveText } from './briefingText';
import { connectSim } from './connectSim';
import { Flow } from './flow';
import { type Action, actionFor } from './keys';
import { mapPicture } from './mapPicture';
import { parseMenu } from './menu';
import { localPersist } from './persist';
import { rightClicked, type ScreenPoint } from './pointer';
import { prepIntel } from './prepIntelText';
import { loadBest, loadTutorialProgress, recordMedal, recordTutorialDone } from './progress';
import { pinnedSeed, seeds } from './seed';
import { loadSettings, saveSettings } from './settings';
import { connectSound, type Sound } from './sound';
import { ToolHost } from './ToolHost';
import { connectTutorial } from './tutorial/connect';
import { keyAllowed, type TutorialWire } from './tutorial/wire';

/** Casts, not checks: TS widens JSON strings, so `"impassable"` or `"attacker"` can't be
 * matched against their unions at compile time. The sim validates everything it gets. */
const CONTENT = { units, weapons, movement, combat, behavior, structures, orders, territory, doctrines, abilities, air } as ContentDef;
/** The missions by id. The list shows the ones `content/menu.json` names; `?mission=<id>`
 * opens any of them: a mission with an objective at its briefing, a debug battle
 * (`river-crossing`, `river-battle`, `river-breach`: both sides placed) straight away.
 * `river-hold`, `river-hold-quiet` and `river-wire` are short missions for the e2e tests;
 * `river-town-endless` tries the enemy commander's pool over generated waves (plan M17);
 * `river-air` puts AA on both sides and gives the player the air strike (plan M18);
 * `river-helicopters` gives the player a helipad, the gunship, the airlift and the
 * paratroopers (plan M22);
 * `river-town-air` is *Hold the line* with air and AA for both sides, the radar and the SAM
 * battery for sale, and its defense as the example (plans M18, M19).
 * Casts, like the content. */
const MISSIONS = {
  'river-town': riverTown,
  'river-town-bridges': riverTownBridges,
  'river-town-tutorial': riverTownTutorial,
  'river-crossing': riverCrossing,
  'river-battle': riverBattle,
  'river-air': riverAir,
  'river-helicopters': riverHelicopters,
  'river-breach': riverBreach,
  'river-hold': riverHold,
  'river-hold-quiet': riverHoldQuiet,
  'river-wire': riverWire,
  'river-town-endless': riverTownEndless,
  'river-town-air': riverTownAir,
} as unknown as Record<string, MissionSetup>;
/** The missions made for maps from the editor: `content/missions/<map>/<id>.json` (not the
 * examples), keyed `<map>/<id>`. Each plays on its own map (`?map=<map>`). */
const YOUR_MISSIONS: Record<string, MissionSetup> = Object.fromEntries(
  Object.entries(import.meta.glob(['../../../content/missions/*/*.json', '!../../../content/missions/*/*.example.json'], { eager: true, import: 'default' })).flatMap(
    ([path, setup]) => {
      const m = /missions\/([^/]+)\/([^/]+)\.json$/.exec(path);
      return m ? [[`${m[1]}/${m[2]}`, setup as MissionSetup]] : [];
    },
  ),
);
Object.assign(MISSIONS, YOUR_MISSIONS);
/** Example defenses, by mission: `content/missions/<id>.example.json` (M11.2 ships the
 * first). */
const EXAMPLES: Record<string, Defense> = Object.fromEntries(
  Object.entries(import.meta.glob(['../../../content/missions/*.example.json', '../../../content/missions/*/*.example.json'], { eager: true, import: 'default' })).map(
    ([path, defense]) => [
      // `river-town` for missions/river-town.example.json, `valley/hold` for missions/valley/hold.example.json.
      /missions\/(?:([^/]+)\/)?([^/]+)\.example\.json$/.exec(path)?.slice(1).filter(Boolean).join('/') ?? path,
      defense as Defense,
    ],
  ),
);
EXAMPLES['river-town-air'] = riverTownAirDefense as unknown as Defense;
/** The maps by name: `content/maps/<name>.json` (the sim's), `<name>.drawing.json` (the
 * battlefield's look) and `<name>.svg` (the minimap's and the cards'), each in its own chunk
 * or file, loaded when the map is played. */
const MAP_FILES = import.meta.glob<{ default: unknown }>('../../../content/maps/*.json');
const MAP_SVGS = import.meta.glob<string>('../../../content/maps/*.svg', { query: '?url', import: 'default' });
/** The mission `?map=<name>` plays on a map without missions: the starter. */
const TEST_PLAY = 'test-play';
/** The map played unless `?map=<name>` names another. */
const FIRST_MAP = 'river-town';
const MENU = parseMenu(menuJson, Object.keys(MISSIONS));
const LISTED = MENU.missions.map((m) => m.id);
/** The battle behind the title, before a mission is chosen. */
const FIRST = 'river-town';
/** The tutorial's mission and seed (the script is checked once the map is there). */
const TUTORIAL = { mission: tutorialJson.mission, seed: BigInt(tutorialJson.seed) };
/** How often the frame meter's numbers are copied into the store. */
const FRAME_SAMPLE_MS = 500;
const LEFT = 0;
const RIGHT = 2;

export async function start(): Promise<void> {
  const battlefield = requireElement('battlefield');
  const ui = requireElement('ui');
  const params = new URLSearchParams(window.location.search);
  /** `?capture=<tick>` (`npm run capture:backdrop`): no UI, everyone shown, at 4x, and the
   * clock stops at that tick so the picture can be taken. */
  const capture = params.has('capture');
  const captureTick = Number(params.get('capture') || 0);
  /** `?tutorial=fast` (the e2e test): the tutorial's watches run fast too. */
  const tutorialFast = params.get('tutorial') === 'fast';
  /** A fresh seed each battle (`?seed=<n>` pins it); logged, so a playtest can be replayed. */
  const nextSeed = seeds(pinnedSeed(params.get('seed')));
  const seed = (): bigint => {
    const s = nextSeed();
    console.info(`Battle seed ${s} (?seed=${s} plays it again)`);
    return s;
  };

  const persist = localPersist();
  const view = useViewModel.getState();
  const settings = loadSettings(persist);
  view.setSettings(settings);
  view.setBest(loadBest(persist));
  view.setTutorialProgress(loadTutorialProgress(persist));
  view.setDebugPanel(params.has('debug') ? 'shown' : 'hidden');
  view.setTitle({ ...MENU.title, platform: navigator.userAgent.includes('Electron') ? 'desktop' : 'web' });
  ui.dataset.keyHints = settings.keyHints;
  if (capture) ui.hidden = true;

  const sim = new WorkerSimClient();
  const mapName = params.get('map') ?? FIRST_MAP;
  // The UI shows "loading" before the map and the renderer are ready; the tools and the
  // tutorial come then.
  const parts: { host?: ToolHost; renderer?: Renderer; map?: MapDef; tutorial?: TutorialWire | undefined; sound?: Sound } = {};
  /** The sim behind the tutorial's gate: every command the player sends goes through it. */
  const gated = {
    send: (commands: Command[]) => {
      const passed = parts.tutorial ? parts.tutorial.gate(commands) : commands;
      if (passed.length > 0) {
        sim.send(passed);
        parts.sound?.commands(passed);
      }
    },
  };
  /** Per battle: the tools and the debrief marks reset; the approaches and the Intel for
   * the mission about to start. */
  const prepare = (setup: MissionSetup) => {
    parts.host?.reset();
    parts.renderer?.setResult(undefined);
    const map = parts.map;
    if (!map) return;
    parts.renderer?.setApproaches(approaches(setup, map, decodeSectors(map), units));
    view.setPrepIntel(prepIntel(setup, map, units));
  };
  const flow = new Flow({
    sim,
    view,
    missions: MISSIONS,
    listed: LISTED,
    examples: EXAMPLES,
    seed,
    onReset: prepare,
    onMedal: (mission, tier) => view.setBest(recordMedal(persist, useViewModel.getState().best, mission, tier)),
    onQuit: () => window.close(),
    // The tutorial plays on River town only.
    tutorial: mapName === FIRST_MAP ? TUTORIAL : undefined,
    onTutorial: (event) => (event === 'started' ? parts.tutorial?.start() : parts.tutorial?.stop()),
  });
  const send = (order: { kind: 'startAssault' } | { kind: 'blow'; bridge: number }) => gated.send([{ player: PLAYER, order }]);
  const setSpeed = (speed: ClockSpeed) => {
    if (!parts.tutorial?.ownsSpeed()) sim.setSpeed(speed);
  };
  const applySettings = (next: Settings) => {
    view.setSettings(next);
    saveSettings(persist, next);
    ui.dataset.keyHints = next.keyHints;
    parts.renderer?.setQuality(next.quality);
  };
  /** The tutorial plays on River town: from another map's page, that page loads first
   * (`?play=tutorial`). */
  const startTutorial = () => {
    if (mapName === FIRST_MAP) flow.startTutorial();
    else window.location.assign('?play=tutorial');
  };
  /** Unfolds the Recruit panel, or folds it and puts a unit picked from it away. */
  const toggleRecruit = () => {
    const state = useViewModel.getState();
    if (!canRecruit(state)) return;
    view.setRecruitPanel(state.recruitPanel === 'shown' ? 'hidden' : 'shown');
    if (state.recruitPanel === 'shown' && state.tool.kind === 'recruit') parts.host?.key('Escape');
  };
  const actions: UiActions = {
    onContinue: () => flow.continue(),
    onTutorial: startTutorial,
    onMissions: () => flow.toMissions(),
    onSettings: () => flow.settings(),
    onCloseSettings: () => flow.closeSettings(),
    onSettingsChange: applySettings,
    onQuit: () => flow.quit(),
    onTitle: () => flow.toTitle(),
    onHighlight: (mission) => flow.highlightMission(mission),
    onChoose: (mission) => {
      // A mission of another map plays on its map: the page loads it.
      const map = mapOf(mission);
      if (map !== mapName) window.location.assign(`?map=${encodeURIComponent(map)}&mission=${encodeURIComponent(mission)}`);
      else flow.choose(mission);
    },
    onRecover: () => flow.recover(),
    onToPrep: () => flow.toPrep(),
    onPause: () => flow.pause(),
    onResume: () => flow.resume(),
    onRestart: () => flow.retry(),
    onQuitToMissions: () => flow.toMissions(),
    onQuitToTitle: () => flow.toTitle(),
    onSpeed: setSpeed,
    onTool: (tool) => parts.host?.choose(tool),
    onView: (next) => {
      sim.setView(next);
      useViewModel.getState().setView(next);
    },
    onStart: () => send({ kind: 'startAssault' }),
    onBlow: (bridge) => send({ kind: 'blow', bridge }),
    onLook: (point) => parts.renderer?.lookAt(point),
    onHold: () => parts.host?.hold(),
    onArm: (order) => parts.host?.arm(order),
    onRecruit: () => toggleRecruit(),
    onLoadExample: () => flow.loadExample(),
    onClear: () => flow.loadDefense(undefined),
    onRadioLog: () => flow.toggleRadioLog(),
    onTryAgain: () => flow.tryAgain(),
    onChangeDefense: () => flow.retry(),
    onFrame: (rect) => parts.renderer?.fitInto(rect),
    onTutorialNext: () => parts.tutorial?.next(),
    onTutorialLeave: () => {
      parts.tutorial?.leave();
      flow.toTitle();
    },
    onPlayNext: () => actions.onChoose(tutorialJson.next),
  };
  createRoot(ui).render(createElement(App, { actions }));
  view.setYourMaps(yourMaps());
  const [{ map, look, svg }, renderer] = await Promise.all([
    loadMap(mapName),
    Renderer.mount(battlefield, { onZoom: view.setZoom, onCamera: view.setCamera, quality: settings.quality }),
    loadMapFont(),
  ]);
  parts.map = map;
  parts.renderer = renderer;
  parts.sound = connectSound(sim, map, ui);
  renderer.setLook(look);
  view.setPicture(mapPicture(map, svg));
  // The map editor's Test play: another map has no missions of its own, so it gets one
  // made for it, and the list (River town's missions) stays empty.
  if (mapName !== FIRST_MAP) MISSIONS[TEST_PLAY] = await starter(map, starterTemplate as StarterTemplate);
  // The menu's missions, each on its own map, while one of their maps is loaded (on a map
  // from the editor the list stays empty).
  const cardMaps = LISTED.some((id) => mapOf(id) === mapName) ? await listedMaps(mapName, map, svg) : new Map<string, CardMap>();
  view.setMissions(
    LISTED.flatMap((id, i) => {
      const setup = MISSIONS[id];
      const menu = MENU.missions[i];
      const own = cardMaps.get(mapOf(id));
      if (!setup || !menu || !own) return [];
      const abilityName = (ability: string) => abilities.find((a) => a.id === ability)?.name ?? ability;
      return [missionCard(id, i + 1, setup, { menu, map: own.map, picture: own.picture, abilityName, example: id in EXAMPLES })];
    }),
  );
  const host = new ToolHost(gated, map, view, renderer);
  parts.host = host;
  const tutorial =
    mapName === FIRST_MAP
      ? connectTutorial({
          json: tutorialJson,
          content: { units, structures, abilities },
          missions: MISSIONS,
          map,
          renderer,
          battlefield,
          flow,
          sim,
          tools: host,
          fastWatch: tutorialFast,
          onFinished: () => view.setTutorialProgress(recordTutorialDone(persist)),
        })
      : undefined;
  parts.tutorial = tutorial;
  // Offered on the title of every map (`connectTutorial` sets it on River town).
  if (!tutorial) view.setTutorialNext({ mission: tutorialJson.next, name: MISSIONS[tutorialJson.next]?.briefing?.name ?? tutorialJson.next });
  connectSim(
    sim,
    map,
    view,
    renderer,
    (snapshot, catalog, events) => {
      host.update(snapshot, catalog);
      tutorial?.observe(snapshot, events);
    },
    {
      onReady: () => tutorial?.ready(),
      onDefense: (defense) => flow.defenseReported(defense),
      onResolved: (result) => {
        renderer.setResult(result);
        flow.resolved(result);
      },
    },
  );

  // The camera and the tools listen only in a battle with nothing over it.
  const battleInFront = () => {
    const screen = useViewModel.getState().screen;
    return screen.kind === 'battle' && screen.overlay === 'none';
  };
  useViewModel.subscribe((state, previous) => {
    if (state.screen !== previous.screen) renderer.setInput(battleInFront() || capture ? 'on' : 'off');
    if (state.debugPanel !== previous.debugPanel) ui.dataset.debug = state.debugPanel;
    if (state.camera !== previous.camera) tutorial?.refresh();
    // A panel that grows (a squad selected, a tool picked) moves the holes over it.
    if (state.selection !== previous.selection || state.tool !== previous.tool) requestAnimationFrame(() => tutorial?.refresh());
  });
  window.addEventListener('resize', () => tutorial?.refresh());
  // A locked tutorial card refuses left clicks outside its holes, on the map and the HUD
  // alike, before anything else hears them; its own card and the Menu button still work.
  const refuse = (event: MouseEvent) => {
    if (event.button !== LEFT || !tutorial || !battleInFront()) return;
    if (event.target instanceof Element && event.target.closest('.tutorial-card, .menu-button')) return;
    if (!tutorial.blocks({ x: event.clientX, y: event.clientY })) return;
    event.stopPropagation();
    event.preventDefault();
  };
  window.addEventListener('pointerdown', refuse, { capture: true });
  window.addEventListener('click', refuse, { capture: true });
  ui.dataset.debug = useViewModel.getState().debugPanel;
  renderer.setInput('off');

  // The left button belongs to the active tool (select, a selection window, or place);
  // middle-drag, right-drag, wheel and keys to the camera. A right *click* (pressed and let
  // go without panning) orders the selected squads, or puts a palette or ability tool away;
  // with Ctrl a right drag draws a zone for them instead of panning. Moves go to the tool
  // too, for drags, a structure's footprint and an ability's circle. A locked tutorial card
  // takes no right-click order outside its holes (panning still works).
  const worldAt = (event: PointerEvent) => {
    const rect = battlefield.getBoundingClientRect();
    return renderer.screenToWorld({ x: event.clientX - rect.left, y: event.clientY - rect.top });
  };
  const modifiers = (event: PointerEvent) => ({ shift: event.shiftKey, ctrl: event.ctrlKey });
  let rightDown: { at: ScreenPoint; ctrl: boolean } | undefined;
  battlefield.addEventListener('pointerdown', (event) => {
    if (!battleInFront()) return;
    if (event.button === RIGHT) {
      rightDown = { at: { x: event.clientX, y: event.clientY }, ctrl: event.ctrlKey };
      const at = worldAt(event);
      if (at && event.ctrlKey) host.orderDown(at, modifiers(event));
      return;
    }
    if (event.button !== LEFT) return;
    const at = worldAt(event);
    if (at) host.pointerDown(at, modifiers(event));
  });
  battlefield.addEventListener('pointermove', (event) => {
    if (!battleInFront()) return;
    const at = worldAt(event);
    if (at) host.pointerMove(at, modifiers(event));
  });
  window.addEventListener('pointerup', (event) => {
    if (event.button === RIGHT) {
      const down = rightDown;
      rightDown = undefined;
      const up = { x: event.clientX, y: event.clientY };
      if (!down || !battleInFront() || !(down.ctrl || rightClicked(down.at, up))) return;
      if (tutorial?.blocks(up)) return;
      const at = worldAt(event);
      if (at) host.rightClick(at, modifiers(event));
      return;
    }
    if (event.button !== LEFT || !battleInFront()) return;
    const at = worldAt(event);
    if (at) host.pointerUp(at);
  });

  // One key listener (plan M11.1, Decision 14).
  const perform = (action: Action) => {
    const state = useViewModel.getState();
    const screen = state.screen;
    const abilityOrder = state.abilities.map((a) => a.index);
    if (battleInFront() && !keyAllowed(action, tutorial?.expected(), state.mission, abilityOrder)) return;
    switch (action.kind) {
      case 'continue':
        if (state.suspended !== undefined) flow.continue();
        else flow.toMissions();
        break;
      case 'tutorial':
        if (state.tutorialNext) startTutorial();
        break;
      case 'playNext':
        actions.onPlayNext();
        break;
      case 'missions':
      case 'debriefMissions':
        flow.toMissions();
        break;
      case 'settings':
        flow.settings();
        break;
      case 'quit':
        if (state.title.platform === 'desktop') flow.quit();
        break;
      case 'back':
        if (screen.kind === 'missions') flow.toTitle();
        else if (screen.kind === 'briefing') flow.toMissions();
        else if (screen.kind === 'battle' && screen.overlay === 'radioLog') flow.toggleRadioLog();
        else flow.closeSettings();
        break;
      case 'play':
        flow.playHighlighted();
        break;
      case 'nextCard':
        flow.moveHighlight(action.by);
        break;
      case 'toPrep':
        if (state.sim.kind === 'running') flow.toPrep();
        break;
      case 'slot':
        if (state.mission?.phase === 'prep') {
          const { units: palette, structures: built } = state.mission;
          const unit = palette[action.index];
          const structure = built[action.index - palette.length];
          if (unit) host.choose({ kind: 'deploy', unit: unit.index });
          else if (structure) host.choose({ kind: 'build', structure: structure.index });
        } else host.key(String(action.index + 1));
        break;
      case 'turn':
        host.key('r');
        break;
      case 'sell':
        host.key('Delete');
        break;
      case 'cancel':
        host.key('Escape');
        break;
      case 'startAssault':
        send({ kind: 'startAssault' });
        break;
      case 'menu':
        flow.pause();
        break;
      case 'hold':
        host.hold();
        break;
      case 'recruit':
        toggleRecruit();
        break;
      case 'slower':
      case 'faster':
        if (state.sim.kind === 'running') setSpeed(nextSpeed(state.sim.clock.speed, action.kind === 'faster' ? 1 : -1));
        break;
      case 'radioLog':
        flow.toggleRadioLog();
        break;
      case 'frameMeter':
        applySettings({ ...state.settings, frameMeter: state.settings.frameMeter === 'show' ? 'hide' : 'show' });
        break;
      case 'debug':
        view.setDebugPanel(state.debugPanel === 'shown' ? 'hidden' : 'shown');
        break;
      case 'resume':
        flow.resume();
        break;
      case 'restart':
        flow.retry();
        break;
      case 'tryAgain':
        flow.tryAgain();
        break;
      case 'changeDefense':
        flow.retry();
        break;
    }
  };
  window.addEventListener('keydown', (event) => {
    if (isTyping(event.target) || event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    const state = useViewModel.getState();
    // Enter reads on: Next on a tutorial card to read.
    const card = state.tutorial.kind === 'card' ? state.tutorial.card : undefined;
    const front = (state.screen.kind === 'battle' && state.screen.overlay === 'none') || state.screen.kind === 'debrief';
    if (event.key === 'Enter' && card?.act === 'read' && front) {
      event.preventDefault();
      tutorial?.next();
      return;
    }
    const armed = state.tool.kind !== 'select' || state.selection !== undefined;
    const action = actionFor(state.screen, state.mission?.phase, event.key, armed);
    if (!action) return;
    event.preventDefault();
    perform(action);
  });

  const named = missionFromUrl(params) ?? (TEST_PLAY in MISSIONS ? TEST_PLAY : undefined);
  const first = MISSIONS[named ?? FIRST] ?? (riverTown as unknown as MissionSetup);
  prepare(first);
  sim.start(CONTENT, map, first, seed());
  if (params.get('play') === 'tutorial' && tutorial) flow.startTutorial();
  else flow.open(named);
  if (capture) {
    sim.setView({ kind: 'all' });
    view.setView({ kind: 'all' });
    sim.setSpeed(4);
    const stop = useViewModel.subscribe((state) => {
      if (state.sim.kind !== 'running' || state.sim.tick < captureTick) return;
      stop();
      sim.setPaused(true);
      document.body.dataset.captured = String(state.sim.tick);
    });
  }
  // The frames' cost, and the ticks that arrived since the last sample (none after a restart).
  let sampled = { tick: 0, atMs: performance.now() };
  setInterval(() => {
    const state = useViewModel.getState();
    const atMs = performance.now();
    const tick = state.sim.kind === 'running' ? state.sim.tick : 0;
    const ticksPerSecond = tick >= sampled.tick && atMs > sampled.atMs ? (1000 * (tick - sampled.tick)) / (atMs - sampled.atMs) : 0;
    sampled = { tick, atMs };
    view.setFrame({ ...renderer.frameStats(), ticksPerSecond });
  }, FRAME_SAMPLE_MS);
}

type CardMap = { map: MapDef; picture: MapPicture };

/** The maps of the menu's missions, for their cards: the loaded one, and the others read
 * from their files. */
async function listedMaps(loaded: string, map: MapDef, svg: string): Promise<Map<string, CardMap>> {
  const out = new Map<string, CardMap>([[loaded, { map, picture: mapPicture(map, svg) }]]);
  for (const name of new Set(LISTED.map(mapOf))) {
    const file = MAP_FILES[`../../../content/maps/${name}.json`];
    const url = MAP_SVGS[`../../../content/maps/${name}.svg`];
    if (out.has(name) || !file || !url) continue;
    const [json, picture] = await Promise.all([file(), url()]);
    const other = json.default as MapDef;
    out.set(name, { map: other, picture: mapPicture(other, picture) });
  }
  return out;
}

/** The map a mission plays on: `<map>` of `<map>/<id>`, else the first map. */
function mapOf(mission: string): string {
  return mission.includes('/') ? (mission.split('/')[0] ?? FIRST_MAP) : FIRST_MAP;
}

/** The editor's maps that are built, with their missions; pictures fill in as they load. */
function yourMaps(): YourMap[] {
  const by = new Map<string, YourMap>();
  for (const [id, setup] of Object.entries(YOUR_MISSIONS)) {
    // A mission the menu lists is in the main list, not here too.
    if (LISTED.includes(id)) continue;
    const map = mapOf(id);
    if (!MAP_FILES[`../../../content/maps/${map}.json`]) continue;
    const entry = by.get(map) ?? { map, title: titleOf(map), picture: undefined, missions: [] };
    entry.missions.push({ id, name: setup.briefing?.name ?? id, objective: setupObjectiveText(setup), brief: setup.briefing?.text ?? '' });
    by.set(map, entry);
  }
  const maps = [...by.values()].sort((a, b) => a.map.localeCompare(b.map));
  for (const m of maps) {
    void MAP_SVGS[`../../../content/maps/${m.map}.svg`]?.().then((url) => {
      const now = useViewModel.getState().yourMaps;
      useViewModel.getState().setYourMaps(now.map((x) => (x.map === m.map ? { ...x, picture: url } : x)));
    });
  }
  return maps;
}

/** `test-valley` → `Test valley`. */
function titleOf(name: string): string {
  const words = name.replaceAll('-', ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** One step up or down the speeds, stopping at the ends (from fast-forward: the top). */
function nextSpeed(speed: ClockSpeed, by: 1 | -1): Speed {
  const i = SPEEDS.indexOf(speed as Speed);
  const at = i < 0 ? SPEEDS.length - 1 : i;
  return SPEEDS[Math.min(SPEEDS.length - 1, Math.max(0, at + by))] ?? 1;
}


/** Keys typed into a text field aren't commands (a slider is no text field). */
function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLInputElement) return target.type !== 'range';
  return target.isContentEditable || ['TEXTAREA', 'SELECT'].includes(target.tagName);
}

/** The mission the URL names (`?mission=…`), if it's one of `MISSIONS`. */
function missionFromUrl(params: URLSearchParams): string | undefined {
  const name = params.get('mission') ?? undefined;
  return name !== undefined && name in MISSIONS ? name : undefined;
}

/** The map called `name`, its look and its picture's URL. Casts, like the content above:
 * the sim checks the map, and `harness map build` wrote the drawing. */
async function loadMap(name: string): Promise<{ map: MapDef; look: MapLook; svg: string }> {
  const file = (path: string) => {
    const load = MAP_FILES[`../../../content/maps/${path}`];
    if (!load) throw new Error(`no map "${name}" in content/maps (npm run build:maps)`);
    return load().then((m) => m.default);
  };
  const svg = MAP_SVGS[`../../../content/maps/${name}.svg`];
  if (!svg) throw new Error(`no map "${name}" in content/maps (npm run build:maps)`);
  const [map, drawing, url] = await Promise.all([file(`${name}.json`), file(`${name}.drawing.json`), svg()]);
  return { map: map as MapDef, look: { drawing: drawing as Drawing, buildings: mapStyle.buildings, bridges: mapStyle.bridges }, svg: url };
}

function requireElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing #${id} in index.html`);
  return element;
}
