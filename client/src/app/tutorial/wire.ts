// The tutorial, wired (plan M12, Step 5): the runner gets the facts of every snapshot and
// gates the player's commands; what it says goes to the flow (hold the clock), the sim
// (fast-forward), the store (the card and its holes) and the camera. A new battle needs the
// sim's `ready` before its snapshots count, so a snapshot of the battle before isn't read.
import { type ClockSpeed, type Command, FAST_FORWARD, type TickEvents, type Vec2 } from '../../bridge/protocol';
import type { Snapshot } from '../../bridge/snapshot';
import type { MissionView, ScreenRect, TutorialView, ViewModel, WorldRect } from '../../state/store';
import type { TutorialAnchor } from '../../state/tutorial';
import type { Action } from '../keys';
import { FactLog, type Ground, type TutorialFacts } from './facts';
import { type RunnerOptions, type TutorialClock, type TutorialOutput, TutorialRunner } from './run';
import type { OrderMatch, Target, TutorialScript } from './script';
import { cameraFor, screenRect, type TargetGround } from './targets';

export type TutorialDeps = {
  script: TutorialScript;
  ground: Ground & TargetGround;
  options: RunnerOptions;
  flow: { hold(held: boolean): void };
  sim: { setSpeed(speed: ClockSpeed): void };
  view: Pick<ViewModel, 'setTutorial'>;
  camera: { lookAt(point: Vec2): void };
  /** Puts the armed tool away: each card starts from selecting. */
  tools: { putAway(): void };
  /** The camera's view (m) and the battlefield on the screen (px). */
  look: () => { camera: WorldRect | undefined; viewport: ScreenRect };
  /** An anchored element's place on the screen, if it's shown. */
  measure: (anchor: TutorialAnchor) => ScreenRect | undefined;
  /** Runs `f` after the next render (the holes of new elements). */
  later: (f: () => void) => void;
  /** The last card was reached. */
  onFinished: () => void;
};

/** The margin around a hole, px. */
const HOLE_PAD = 8;

type Running = { kind: 'running'; runner: TutorialRunner; log: FactLog; battle: 'waiting' | 'ready' };

export class TutorialWire {
  private run: { kind: 'off' } | Running = { kind: 'off' };
  private facts: TutorialFacts | undefined;
  private clock: TutorialClock | undefined;
  private shown: { card: string | undefined; view: string } = { card: undefined, view: '' };
  private current: TutorialView = { kind: 'off' };
  private out: TutorialOutput | undefined;

  constructor(private readonly deps: TutorialDeps) {}

  /** The tutorial (again) from its first step; its battle is on its way. */
  start(): void {
    this.run = { kind: 'running', runner: new TutorialRunner(this.deps.script, this.deps.ground, this.deps.options), log: new FactLog(), battle: 'waiting' };
    this.facts = undefined;
    this.clock = undefined;
    this.shown = { card: undefined, view: '' };
    this.deps.sim.setSpeed(1);
    this.apply(this.run.runner.output());
  }

  /** The screen left the tutorial. */
  stop(): void {
    if (this.run.kind === 'off') return;
    this.run = { kind: 'off' };
    if (this.clock === 'fast') this.deps.sim.setSpeed(1);
    this.clock = undefined;
    this.out = undefined;
    this.show({ kind: 'off' });
  }

  /** The sim built a battle: from now on its snapshots are the tutorial's. */
  ready(): void {
    if (this.run.kind === 'running') this.run.battle = 'ready';
  }

  observe(snapshot: Snapshot, events: readonly TickEvents[]): void {
    if (this.run.kind !== 'running' || this.run.battle !== 'ready') return;
    this.facts = this.run.log.read(snapshot, events);
    this.apply(this.run.runner.observe(this.facts));
  }

  /** The commands the tutorial lets through to the sim. */
  gate(commands: readonly Command[]): Command[] {
    if (this.run.kind !== 'running') return [...commands];
    const runner = this.run.runner;
    const passed = commands.filter((c) => runner.sent(c));
    this.apply(runner.output());
    return passed;
  }

  next(): void {
    if (this.run.kind === 'running') this.apply(this.run.runner.next());
  }

  leave(): void {
    if (this.run.kind === 'running') this.apply(this.run.runner.leave());
  }

  /** The camera moved or the window changed: the holes again. */
  refresh(): void {
    if (this.out) this.showOutput(this.out);
  }

  /** The order a locked card waits for; none when nothing is locked. */
  expected(): OrderMatch | undefined {
    if (this.run.kind !== 'running') return undefined;
    const state = this.run.runner.current();
    if (state.kind !== 'card') return undefined;
    const act = this.deps.script.steps[state.step]?.act;
    return act?.kind === 'do' && act.others === 'drop' ? act.order : undefined;
  }

  /** Whether the speed is the tutorial's now (a card in the assault, or fast-forward). */
  ownsSpeed(): boolean {
    return this.clock === 'held' || this.clock === 'fast';
  }

  /** Whether a left click at `at` (client px) is outside every hole of a locked card. */
  blocks(at: { x: number; y: number }): boolean {
    const view = this.current;
    if (view.kind !== 'card' || view.card.lock !== 'locked') return false;
    return !view.holes.some((h) => at.x >= h.x && at.x <= h.x + h.width && at.y >= h.y && at.y <= h.y + h.height);
  }

  private apply(out: TutorialOutput): void {
    this.out = out;
    if (out.clock !== this.clock) {
      const before = this.clock;
      this.clock = out.clock;
      this.deps.flow.hold(out.clock === 'held');
      if (out.clock === 'fast') this.deps.sim.setSpeed(FAST_FORWARD);
      else if (before === 'fast') this.deps.sim.setSpeed(1);
    }
    const card = out.card?.id;
    if (card !== this.shown.card) {
      this.shown.card = card;
      const at = cameraFor(out.show, this.facts, this.deps.ground);
      if (at) this.deps.camera.lookAt(at);
      if (card) this.deps.tools.putAway();
      if (out.card?.act === 'end') this.deps.onFinished();
      this.deps.later(() => this.refresh());
    }
    this.showOutput(out);
  }

  private showOutput(out: TutorialOutput): void {
    if (this.run.kind === 'off') return;
    this.show(out.card ? { kind: 'card', card: out.card, holes: this.holes(out.show) } : { kind: 'running', pace: out.clock === 'fast' ? 'fast' : 'normal' });
  }

  private show(view: TutorialView): void {
    this.current = view;
    const key = JSON.stringify(view);
    if (key === this.shown.view) return;
    this.shown.view = key;
    this.deps.view.setTutorial(view);
  }

  private holes(show: readonly Target[]): ScreenRect[] {
    const { camera, viewport } = this.deps.look();
    return show.flatMap((target) => {
      const rect =
        target.kind === 'ui' ? this.deps.measure(target.anchor) : camera && screenRect(target, this.facts, this.deps.ground, camera, viewport);
      if (!rect) return [];
      return [{ x: Math.round(rect.x - HOLE_PAD), y: Math.round(rect.y - HOLE_PAD), width: Math.round(rect.width + 2 * HOLE_PAD), height: Math.round(rect.height + 2 * HOLE_PAD) }];
    });
  }
}

/**
 * Whether a key's action may run while a card waits for `expected` (plan M12, Step 5): the
 * menu, Esc, the frame meter and the debug panel always; a palette or ability key only for
 * the expected unit, structure or ability; Enter only when it's the assault the card waits
 * for.
 */
export function keyAllowed(action: Action, expected: OrderMatch | undefined, mission: MissionView | undefined, abilities: readonly number[]): boolean {
  if (!expected) return true;
  switch (action.kind) {
    case 'menu':
    case 'cancel':
    case 'frameMeter':
    case 'debug':
      return true;
    case 'slot': {
      if (mission?.phase === 'prep') {
        const unit = mission.units[action.index];
        const structure = mission.structures[action.index - mission.units.length];
        if (expected.kind === 'deploy') return unit?.index === expected.unit;
        if (expected.kind === 'build') return structure?.index === expected.structure;
        return false;
      }
      return expected.kind === 'useAbility' && abilities[action.index] === expected.ability;
    }
    case 'turn':
      return expected.kind === 'build';
    case 'startAssault':
      return expected.kind === 'startAssault';
    default:
      return false;
  }
}
