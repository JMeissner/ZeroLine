// The screen flow (plan M10, Decision 11): missions → briefing → battle (prep and assault,
// as the snapshot says) → debrief. Retry starts the mission again with the defense the sim
// reported when the assault started, so the plan is still there to change. The only writer
// of the store's `screen`.
import { DEFAULT_VIEW, type Defense, type MissionSetup, type View } from '../bridge/protocol';
import type { MissionId, Screen, ViewModel } from '../state/store';

/** What the flow drives. */
export type FlowDeps = {
  sim: { restart(mission: MissionSetup): void; setView(view: View): void };
  view: Pick<ViewModel, 'setScreen' | 'setView' | 'setDebrief'>;
  /** The missions by id, as their setup files. */
  missions: Readonly<Record<MissionId, MissionSetup>>;
  /** Resets what the client keeps per battle besides the store (the tools, the debrief
   * marks). */
  onReset: () => void;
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

export class Flow {
  private screen: Screen = { kind: 'loading' };
  /** The defense the sim reported when the last assault started. */
  private defense: Defense | undefined;

  constructor(private readonly deps: FlowDeps) {}

  /** The first screen: the mission the URL names (`running` is the one the sim was started
   * with): its briefing, or a debug battle straight away; or the list. */
  open(mission: MissionId | undefined): void {
    const setup = mission === undefined ? undefined : this.deps.missions[mission];
    if (mission === undefined || !setup) this.show({ kind: 'missions' });
    else this.show(hasObjective(setup) ? { kind: 'briefing', mission } : { kind: 'battle', mission });
  }

  /** A mission picked from the list: its battle is built behind the briefing. */
  choose(mission: MissionId): void {
    const setup = this.deps.missions[mission];
    if (!setup) return;
    this.defense = undefined;
    this.begin(setup);
    this.show(hasObjective(setup) ? { kind: 'briefing', mission } : { kind: 'battle', mission });
  }

  /** From the briefing to prep. */
  toPrep(): void {
    if (this.screen.kind === 'briefing') this.show({ kind: 'battle', mission: this.screen.mission });
  }

  /** The assault started with this defense standing. */
  defenseReported(defense: Defense): void {
    this.defense = defense;
  }

  /** The battle was decided: the debrief, over the frozen field, with the fog lifted. */
  resolved(): void {
    if (this.screen.kind !== 'battle') return;
    this.setView({ kind: 'all' });
    this.show({ kind: 'debrief', mission: this.screen.mission });
  }

  /** Retry (from the debrief) or Restart (in the battle): the same mission again, in prep,
   * with the last defense placed. */
  retry(): void {
    const screen = this.screen;
    if (screen.kind !== 'battle' && screen.kind !== 'debrief') return;
    const setup = this.deps.missions[screen.mission];
    if (!setup) return;
    this.begin(withDefense(setup, this.defense));
    this.show({ kind: 'battle', mission: screen.mission });
  }

  /** Back to the list. */
  toMissions(): void {
    this.setView(DEFAULT_VIEW);
    this.show({ kind: 'missions' });
  }

  current(): Screen {
    return this.screen;
  }

  private begin(setup: MissionSetup): void {
    this.deps.onReset();
    this.deps.view.setDebrief(undefined);
    this.setView(DEFAULT_VIEW);
    this.deps.sim.restart(setup);
  }

  private setView(view: View): void {
    this.deps.sim.setView(view);
    this.deps.view.setView(view);
  }

  private show(screen: Screen): void {
    this.screen = screen;
    this.deps.view.setScreen(screen);
  }
}
