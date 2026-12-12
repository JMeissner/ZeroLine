// Wires the sound (plan M11.4): the sim's events and the snapshot's vehicles and strikes,
// the camera, the screen and the settings go into the mixer; what it decides goes to Web
// Audio. Nothing goes back to the sim. The audio starts on the player's first click or key.
import soundsJson from '../../../content/sounds.json';
import { AudioOut } from '../audio/AudioOut';
import { parseSounds, type SoundBank } from '../audio/bank';
import { commandCue, type CueContext, uiCue } from '../audio/cues';
import { Mixer, type LoopSource, type MusicSlot, type Scene } from '../audio/mixer';
import { loopSources } from '../audio/sources';
import type { Catalog, Clock, Command, MapDef, TickEvents } from '../bridge/protocol';
import type { Phase, SuppliesView } from '../bridge/snapshot';
import type { SimClient } from '../bridge/SimClient';
import { type Screen, type Settings, type SimView, type ToolState, useViewModel } from '../state/store';
import { TICKS_PER_SECOND } from './battleViews';

/** Every file under content/sounds/, by its path there (`shots/rifle-1.ogg`). */
const FILES: Record<string, string> = Object.fromEntries(
  Object.entries(import.meta.glob<string>('../../../content/sounds/**/*.ogg', { query: '?url', import: 'default', eager: true })).map(([path, url]) => [
    path.replace(/^.*content\/sounds\//, ''),
    url,
  ]),
);
/** How often the loops and the strikes' warnings are looked at between snapshots, ms. */
const FRAME_MS = 100;

/** What the rest of the app tells the sound. */
export type Sound = {
  /** The player sent these commands (a squad placed, an ability cast). */
  commands(commands: readonly Command[]): void;
};

const SILENT: Sound = { commands: () => {} };

/** Starts the sound for `map`'s battles; `ui` is the interface's root (its buttons click). */
export function connectSound(sim: SimClient, map: MapDef, ui: HTMLElement): Sound {
  let bank: SoundBank;
  try {
    bank = parseSounds(soundsJson, Object.keys(FILES));
  } catch (error) {
    console.error('content/sounds.json:', error);
    return SILENT;
  }
  const mixer = new Mixer(bank);
  const out = new AudioOut(bank, FILES, (file, seconds) => mixer.setDuration(file, seconds));
  const unlock = () => out.unlock();
  window.addEventListener('pointerdown', unlock, { capture: true });
  window.addEventListener('keydown', unlock, { capture: true });
  ui.addEventListener('click', (event) => {
    if (event.target instanceof Element && event.target.closest('button')) mixer.cue(uiCue('click'));
  });

  let events: TickEvents[] = [];
  let tick = 0;
  let clock: Clock | undefined;
  let sources: LoopSource[] = [];
  let ids: { units: string[]; abilities: string[] } = { units: [], abilities: [] };
  const run = () => {
    const state = useViewModel.getState();
    const scene = sceneOf(state.screen, clock);
    const speed = clock?.kind === 'running' ? clock.speed : 0;
    const music = musicSlot(state.screen, state.mission?.phase);
    const frame = mixer.frame({ nowMs: performance.now(), tick, speed, scene, music, view: state.camera, events, sources });
    events = [];
    out.play(frame, scene);
  };
  sim.onMessage((event) => {
    switch (event.kind) {
      case 'ready':
        mixer.setContext(cueContext(event.catalog, map));
        ids = { units: event.catalog.units.map((u) => u.id), abilities: event.catalog.abilities.map((a) => a.id) };
        clock = event.clock;
        tick = event.status.tick;
        events = [];
        break;
      case 'snapshot':
        events.push(...event.events);
        tick = event.snapshot.tick;
        clock = event.clock;
        sources = loopSources(event.snapshot, ids.units, ids.abilities);
        run();
        break;
      case 'clock':
        clock = event.clock;
        break;
      case 'error':
        break;
    }
  });
  setInterval(run, FRAME_MS);

  const settings = useViewModel.getState().settings;
  out.setVolumes(volumes(settings));
  useViewModel.subscribe((state, previous) => {
    if (state.settings !== previous.settings) out.setVolumes(volumes(state.settings));
    for (const name of storeCues(previous, state)) mixer.cue(uiCue(name));
  });

  return { commands: (commands) => commands.forEach((c) => mixer.cue(commandCue(c))) };
}

function volumes(s: Settings) {
  return { master: s.volume, effects: s.effects, music: s.music, sound: s.sound };
}

/** The battle plays when it's in front and its clock runs; a menu over it muffles it. */
export function sceneOf(screen: Screen, clock: Clock | undefined): Scene {
  if (screen.kind !== 'battle') return 'menu';
  if (screen.overlay === 'pause' || screen.overlay === 'settings' || clock?.kind === 'paused') return 'paused';
  return 'battle';
}

/** The music for the screen: the menus', prep's (the briefing leads into it), the
 * assault's, or the debrief's once the battle is decided. */
export function musicSlot(screen: Screen, phase: Phase | undefined): MusicSlot {
  switch (screen.kind) {
    case 'briefing':
      return 'prep';
    case 'battle':
      return phase === 'prep' ? 'prep' : phase === 'resolved' ? 'debrief' : 'assault';
    case 'debrief':
      return 'debrief';
    case 'loading':
    case 'title':
    case 'missions':
      return 'menu';
  }
}

type CueState = { screen: Screen; tool: ToolState; sim: SimView; supplies: SuppliesView };

/** The interface's own sounds, from what changed in the store: an ability armed, the
 * pause menu opened or closed, the speed changed, Supplies earned (the sound's cooldown
 * makes a barrage's bounties one tick). */
export function storeCues(previous: CueState, next: CueState): string[] {
  const out: string[] = [];
  if (next.tool.kind === 'ability' && (previous.tool.kind !== 'ability' || previous.tool.ability !== next.tool.ability)) out.push('arm');
  const overlay = (s: Screen) => (s.kind === 'battle' ? s.overlay : undefined);
  if (overlay(next.screen) === 'pause' && overlay(previous.screen) !== 'pause') out.push('pause');
  if (overlay(previous.screen) === 'pause' && overlay(next.screen) === 'none') out.push('resume');
  if (next.supplies.earned > previous.supplies.earned) out.push('supplies');
  const speed = (s: SimView) => (s.kind === 'running' ? s.clock.speed : undefined);
  const before = speed(previous.sim);
  const after = speed(next.sim);
  if (before !== undefined && after !== undefined && before !== after) out.push('speed');
  return out;
}

/** The ids and places the cues name, for this battle. */
export function cueContext(catalog: Catalog, map: MapDef): CueContext {
  return {
    player: catalog.mission.player === 'attacker' ? 'attacker' : 'defender',
    ticksPerSecond: TICKS_PER_SECOND,
    weapons: catalog.weapons.map((w) => w.id),
    units: catalog.units.map((u) => u.id),
    aircraft: catalog.aircraft.map((a) => a.id),
    abilities: catalog.abilities.map((a) => ({ id: a.id, warning: a.warning })),
    destructibles: map.destructibles.map((d) => ({
      kind: d.kind,
      at: { x: (d.area.x + d.area.width / 2) * map.cellSize, y: (d.area.y + d.area.height / 2) * map.cellSize },
    })),
  };
}
