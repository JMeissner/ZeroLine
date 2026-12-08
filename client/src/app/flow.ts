// The screen flow (plan M11.1, Decision 3): title → missions → briefing → battle (prep and
// assault, as the snapshot says) → debrief, with overlays over the battle (pause, settings,
// the radio log) and the title (settings). Quit to title keeps the battle in the worker,
// paused, so Continue can show it again; choosing a mission discards it. The worker's clock
// runs only while a battle (or the briefing or debrief) is in front: every menu pauses it.
// Retry starts the mission again with the defense the sim reported when the assault
// started. The tutorial (plan M12) is a battle of its own mode: it starts without a briefing,
// on its own seed; while a card is up it holds the clock (`hold`), and leaving it keeps
// nothing for Continue. The only writer of the store's `screen`, `suspended` and
// `highlight`, and the only one that pauses the worker's clock.
import { DEFAULT_VIEW, type Defense, type MissionResult, type MissionSetup, PLAYER, type Tier, type View } from '../bridge/protocol';
import type { MissionId, Screen, ViewModel } from '../state/store';

/** What the flow drives. */
export type FlowDeps = {
  sim: {
    restart(mission: MissionSetup, seed: bigint): void;
    setView(view: View): void;
    setPaused(paused: boolean): void;
    send(commands: { player: number; order: { kind: 'startAssault' } }[]): void;
  };
  view: Pick<ViewModel, 'setScreen' | 'setView' | 'setDebrief' | 'setSuspended' | 'setHighlight'>;
  /** The missions by id, as their setup files; `listed` is the list's order. */
  missions: Readonly<Record<MissionId, MissionSetup>>;
  listed: readonly MissionId[];
  /** Example defenses by mission (Load example defense). */
  examples?: Readonly<Record<MissionId, Defense>>;
  /** The seed for the next battle (`app/seed.ts`): a fresh one each time, unless pinned. */
  seed: () => bigint;
  /** Resets what the client keeps per battle besides the store (the tools, the debrief
   * marks, the approaches), for a battle about to start from `setup`. */
  onReset: (setup: MissionSetup) => void;
  /** A win's medal, to keep if it's the best (`app/progress.ts`). */
  onMedal?: (mission: MissionId, tier: Tier) => void;
  /** Quit from the title (desktop only). */
  onQuit?: () => void;
  /** The tutorial's mission and seed (`content/tutorial.json`). */
  tutorial?: { mission: MissionId; seed: bigint } | undefined;
  /** A tutorial started (again, from its first step), or the screen left it. */
  onTutorial?: (event: 'started' | 'ended') => void;
};

/** Whether a mission ends on its own (it has an objective) and so has a briefing. */
export function hasObjective(setup: MissionSetup): boolean {
  return setup.objective !== undefined;
}

/** `setup` with `defense` placed at the start (a prep mission; others as they are). */
export function withDefense(setup: MissionSetup, defense: Defense | undefined): MissionSetup {
  if (!defense || setup.start.kind !== 'prep') return setup;
  return { ...setup, start: { ...setup.start, defense } };
}

/** Whether the worker's clock should run behind `screen`: in a battle with nothing over it
 * but the radio log, and behind the briefing and the debrief; not behind a menu. */
export function clockRuns(screen: Screen): boolean {
  switch (screen.kind) {
    case 'battle':
      return screen.overlay === 'none' || screen.overlay === 'radioLog';
    case 'briefing':
    case 'debrief':
      return true;
    case 'loading':
    case 'title':
    case 'missions':
      return false;
  }
}

export class Flow {
  private screen: Screen = { kind: 'loading' };
  /** The defense the sim reported when the last assault started. */
  private defense: Defense | undefined;
  /** The battle Quit to title kept. */
  private suspended: MissionId | undefined;
  private highlight: MissionId | undefined;
  /** What the worker was last told; undefined before the first screen. */
  private paused: boolean | undefined;
  /** Whether a tutorial card stops the clock. */
  private clockHold: 'card' | 'none' = 'none';

  constructor(private readonly deps: FlowDeps) {}

  /** The first screen: the mission the URL names (the sim was started with it): its
   * briefing, or a debug battle straight away; else the title. */
  open(mission: MissionId | undefined): void {
    const setup = mission === undefined ? undefined : this.deps.missions[mission];
    if (mission === undefined || !setup) this.show({ kind: 'title', overlay: 'none' });
    else this.show(hasObjective(setup) ? { kind: 'briefing', mission } : { kind: 'battle', mission, mode: 'mission', overlay: 'none' });
  }

  /** The suspended battle again, paused: the player chooses when it runs. */
  continue(): void {
    if (this.screen.kind !== 'title' || this.suspended === undefined) return;
    const mission = this.suspended;
    this.setSuspended(undefined);
    this.show({ kind: 'battle', mission, mode: 'mission', overlay: 'pause' });
  }

  /** The mission list, from the title, the briefing, the debrief, or the pause menu (Quit
   * to missions discards the battle). */
  toMissions(): void {
    const kind = this.screen.kind;
    if (kind === 'loading' || kind === 'missions') return;
    if (kind === 'battle' || kind === 'debrief') this.setSuspended(undefined);
    this.setView(DEFAULT_VIEW);
    this.show({ kind: 'missions' });
  }

  /** The title: Back from the list, after a failed sim, or Quit to title (which keeps a
   * battle in progress, but not a tutorial). */
  toTitle(): void {
    const screen = this.screen;
    if (screen.kind === 'battle' && screen.mode === 'mission') this.setSuspended(screen.mission);
    if ((screen.kind === 'battle' || screen.kind === 'debrief') && screen.mode === 'tutorial') this.setView(DEFAULT_VIEW);
    this.show({ kind: 'title', overlay: 'none' });
  }

  /** The tutorial from its first step: its mission on its own seed, straight to prep (no
   * briefing). Any suspended battle is gone. */
  startTutorial(): void {
    const tutorial = this.deps.tutorial;
    const setup = tutorial && this.deps.missions[tutorial.mission];
    if (!tutorial || !setup) return;
    this.defense = undefined;
    this.setSuspended(undefined);
    this.begin(setup, tutorial.seed);
    this.clockHold = 'none';
    this.deps.onTutorial?.('started');
    this.show({ kind: 'battle', mission: tutorial.mission, mode: 'tutorial', overlay: 'none' });
  }

  /** A tutorial card stops the clock (`held`), or lets it run again. Only over a tutorial;
   * a menu over it keeps the clock stopped either way. */
  hold(held: boolean): void {
    const next = held ? 'card' : 'none';
    if (next === this.clockHold) return;
    this.clockHold = next;
    this.show(this.screen);
  }

  /** Back to title from the error page: a failed battle isn't kept. */
  recover(): void {
    this.setSuspended(undefined);
    this.setView(DEFAULT_VIEW);
    this.show({ kind: 'title', overlay: 'none' });
  }

  /** A mission picked from the list: its battle is built behind the briefing. Any
   * suspended battle is gone. */
  choose(mission: MissionId): void {
    const setup = this.deps.missions[mission];
    if (!setup) return;
    this.defense = undefined;
    this.setSuspended(undefined);
    this.setHighlight(mission);
    this.begin(setup, this.deps.seed());
    this.show(hasObjective(setup) ? { kind: 'briefing', mission } : { kind: 'battle', mission, mode: 'mission', overlay: 'none' });
  }

  /** The highlighted card moves `by` (← →), wrapping. */
  moveHighlight(by: 1 | -1): void {
    const { listed } = this.deps;
    if (this.screen.kind !== 'missions' || listed.length === 0) return;
    const at = this.highlight === undefined ? -1 : listed.indexOf(this.highlight);
    const next = at < 0 ? 0 : (at + by + listed.length) % listed.length;
    this.setHighlight(listed[next]);
  }

  /** A click on a row of the list: highlights that mission. */
  highlightMission(mission: MissionId): void {
    if (this.screen.kind === 'missions' && this.deps.listed.includes(mission)) this.setHighlight(mission);
  }

  /** Enter on the list: plays the highlighted card. */
  playHighlighted(): void {
    if (this.screen.kind !== 'missions') return;
    const mission = this.highlight ?? this.deps.listed[0];
    if (mission !== undefined) this.choose(mission);
  }

  /** From the briefing to prep. */
  toPrep(): void {
    if (this.screen.kind === 'briefing') this.show({ kind: 'battle', mission: this.screen.mission, mode: 'mission', overlay: 'none' });
  }

  /** Esc or Menu in a battle: the pause menu, and the clock stops. */
  pause(): void {
    const screen = this.screen;
    if (screen.kind === 'battle' && (screen.overlay === 'none' || screen.overlay === 'radioLog')) {
      this.show({ ...screen, overlay: 'pause' });
    }
  }

  /** Resume: the battle runs again. */
  resume(): void {
    const screen = this.screen;
    if (screen.kind === 'battle' && screen.overlay === 'pause') this.show({ ...screen, overlay: 'none' });
  }

  /** Settings, from the title or the pause menu. */
  settings(): void {
    const screen = this.screen;
    if (screen.kind === 'title' && screen.overlay === 'none') this.show({ ...screen, overlay: 'settings' });
    if (screen.kind === 'battle' && screen.overlay === 'pause') this.show({ ...screen, overlay: 'settings' });
  }

  /** Back from settings: to the title, or to the pause menu. */
  closeSettings(): void {
    const screen = this.screen;
    if (screen.kind === 'title' && screen.overlay === 'settings') this.show({ ...screen, overlay: 'none' });
    if (screen.kind === 'battle' && screen.overlay === 'settings') this.show({ ...screen, overlay: 'pause' });
  }

  /** Tab in the assault: the full radio log over the running battle, or away again. */
  toggleRadioLog(): void {
    const screen = this.screen;
    if (screen.kind !== 'battle') return;
    if (screen.overlay === 'none') this.show({ ...screen, overlay: 'radioLog' });
    else if (screen.overlay === 'radioLog') this.show({ ...screen, overlay: 'none' });
  }

  /** The assault started with this defense standing. */
  defenseReported(defense: Defense): void {
    this.defense = defense;
  }

  /** The battle was decided: the debrief, over the frozen field, with the fog lifted. A
   * win's medal is kept if it's the best. */
  resolved(result?: MissionResult): void {
    const screen = this.screen;
    if (screen.kind !== 'battle') return;
    if (result?.card) this.deps.onMedal?.(screen.mission, result.card.tier);
    this.setView({ kind: 'all' });
    this.show({ kind: 'debrief', mission: screen.mission, mode: screen.mode });
  }

  /** Change the defense (the debrief) or Restart (the pause menu): the same mission again,
   * in prep, with the last defense placed. Restart over a tutorial starts it again. */
  retry(): void {
    if (this.mode() === 'tutorial') {
      this.startTutorial();
      return;
    }
    const mission = this.battleMission();
    const setup = mission === undefined ? undefined : this.deps.missions[mission];
    if (mission === undefined || !setup) return;
    this.begin(withDefense(setup, this.defense), this.deps.seed());
    this.show({ kind: 'battle', mission, mode: 'mission', overlay: 'none' });
  }

  /** Try again (the debrief): the same defense, and the assault starts at once. */
  tryAgain(): void {
    if (this.screen.kind !== 'debrief' || this.screen.mode === 'tutorial') return;
    this.retry();
    this.deps.sim.send([{ player: PLAYER, order: { kind: 'startAssault' } }]);
  }

  /** Load example defense (with one) or Clear (without): prep again, with that defense. */
  loadDefense(defense: Defense | undefined): void {
    const mission = this.battleMission();
    const setup = mission === undefined ? undefined : this.deps.missions[mission];
    if (mission === undefined || !setup || this.screen.kind !== 'battle' || this.screen.mode === 'tutorial') return;
    this.defense = undefined;
    this.begin(withDefense(setup, defense), this.deps.seed());
    this.show({ kind: 'battle', mission, mode: 'mission', overlay: 'none' });
  }

  /** Load example defense: the mission's own, if it ships one. */
  loadExample(): void {
    const mission = this.battleMission();
    const example = mission === undefined ? undefined : this.deps.examples?.[mission];
    if (example) this.loadDefense(example);
  }

  /** Quit (desktop): the window closes. */
  quit(): void {
    if (this.screen.kind === 'title') this.deps.onQuit?.();
  }

  current(): Screen {
    return this.screen;
  }

  private battleMission(): MissionId | undefined {
    const screen = this.screen;
    return screen.kind === 'battle' || screen.kind === 'debrief' ? screen.mission : undefined;
  }

  /** The battle's mode, on a battle or its debrief. */
  private mode(): 'mission' | 'tutorial' | undefined {
    const screen = this.screen;
    return screen.kind === 'battle' || screen.kind === 'debrief' ? screen.mode : undefined;
  }

  private begin(setup: MissionSetup, seed: bigint): void {
    this.deps.onReset(setup);
    this.deps.view.setDebrief(undefined);
    this.setView(DEFAULT_VIEW);
    this.deps.sim.restart(setup, seed);
  }

  private setView(view: View): void {
    this.deps.sim.setView(view);
    this.deps.view.setView(view);
  }

  private setSuspended(mission: MissionId | undefined): void {
    this.suspended = mission;
    this.deps.view.setSuspended(mission);
  }

  private setHighlight(mission: MissionId | undefined): void {
    this.highlight = mission;
    this.deps.view.setHighlight(mission);
  }

  private show(screen: Screen): void {
    const wasTutorial = this.mode() === 'tutorial';
    this.screen = screen;
    if (wasTutorial && this.mode() !== 'tutorial') {
      this.clockHold = 'none';
      this.deps.onTutorial?.('ended');
    }
    const paused = !clockRuns(screen) || this.clockHold === 'card';
    if (paused !== this.paused) {
      this.paused = paused;
      this.deps.sim.setPaused(paused);
    }
    this.deps.view.setScreen(screen);
  }
}
