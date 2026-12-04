// The tutorial's step runner (plan M12, Decision 4): a pure state machine over the script.
// Its inputs are the facts of each snapshot, the commands the player sends, Next and Leave;
// its outputs are what the clock should do and the card to show. It holds no game state and
// never sends a command itself.
import type { Command, Order } from '../../bridge/protocol';
import type { TutorialCard } from '../../state/store';
import { TICKS_PER_SECOND } from '../battleViews';
import { type Ground, holds, matches, type TutorialFacts } from './facts';
import type { Step, Target, TutorialScript } from './script';

export type TutorialState =
  /** Before the battle's first snapshot. */
  | { kind: 'starting' }
  /** The card is up: the clock stands in the assault. `problem`: why the last try didn't count. */
  | { kind: 'card'; step: number; problem: string | undefined }
  /** The step's order is on its way: the next snapshot says whether the sim took it. */
  | { kind: 'sent'; step: number; command: Command }
  /** The card is down until the step's `until` or `max` (game ticks from `since`). */
  | { kind: 'waiting'; step: number; order: Order | undefined; since: number }
  /** At 1x until `until` (a tick), then the next card. */
  | { kind: 'watching'; step: number; until: number }
  /** A debrief card was reached before the battle ended: it comes once it has. */
  | { kind: 'toDebrief'; step: number }
  | { kind: 'done' };

/** What the clock should do: stand (a card in the assault), run at 1x, run fast, or run at
 * whatever speed the player picks. */
export type TutorialClock = 'held' | 'normal' | 'fast' | 'player';

export type TutorialOutput = { clock: TutorialClock; card: TutorialCard | undefined; show: readonly Target[] };

export type RunnerOptions = {
  /** `?tutorial=fast` (the e2e test): every `watch` runs fast too. */
  fastWatch: boolean;
};

export class TutorialRunner {
  private state: TutorialState = { kind: 'starting' };
  private latest: TutorialFacts | undefined;

  constructor(
    private readonly script: TutorialScript,
    private readonly ground: Ground,
    private readonly options: RunnerOptions = { fastWatch: false },
  ) {}

  current(): TutorialState {
    return this.state;
  }

  /** A snapshot's facts: moves the state on, and says what to show. */
  observe(facts: TutorialFacts): TutorialOutput {
    this.latest = facts;
    const s = this.state;
    const debrief = this.script.steps.findIndex((step) => step.stage === 'debrief');
    const stage = 'step' in s ? this.script.steps[s.step]?.stage : undefined;
    if (facts.phase === 'resolved' && s.kind !== 'done' && stage !== 'debrief' && s.kind !== 'toDebrief') {
      this.enter(debrief);
      return this.output();
    }
    switch (s.kind) {
      case 'starting':
        this.enter(0);
        break;
      case 'sent': {
        const refused = facts.rejected.find((r) => JSON.stringify(r.command) === JSON.stringify(s.command));
        if (refused) this.state = { kind: 'card', step: s.step, problem: refused.reason };
        else this.acted(s.step, s.command.order);
        break;
      }
      case 'waiting': {
        const then = this.script.steps[s.step]?.then;
        if (!then) {
          this.enter(s.step + 1);
          break;
        }
        const reached = then.until !== undefined && holds(then.until, facts, { order: s.order });
        if (reached || facts.tick - s.since >= then.max * TICKS_PER_SECOND) this.watch(s.step);
        break;
      }
      case 'watching':
        if (facts.tick >= s.until) this.enter(s.step + 1);
        break;
      case 'toDebrief':
        if (facts.phase === 'resolved') this.enter(s.step);
        break;
      case 'card':
      case 'done':
        break;
    }
    return this.output();
  }

  /** Next, on a `read` card. */
  next(): TutorialOutput {
    const s = this.state;
    if (s.kind === 'card' && this.script.steps[s.step]?.act.kind === 'read') this.acted(s.step, undefined);
    return this.output();
  }

  /** Leave tutorial: nothing more is shown or held. */
  leave(): TutorialOutput {
    this.state = { kind: 'done' };
    return this.output();
  }

  /**
   * A command the player sends: whether it may go to the sim (Decision 6). A `do` card lets
   * through the order it asks for, and starts the clock for it; anything else is dropped and
   * the card shows the step's hint, unless the step lets others pass.
   */
  sent(command: Command): boolean {
    const s = this.state;
    if (s.kind !== 'card') return true;
    const act = this.script.steps[s.step]?.act;
    if (act?.kind !== 'do') return true;
    if (matches(act.order, command, this.latest, this.ground)) {
      this.state = { kind: 'sent', step: s.step, command };
      return true;
    }
    if (act.others === 'pass') return true;
    this.state = { ...s, problem: act.hint };
    return false;
  }

  /** What to show and do now. */
  output(): TutorialOutput {
    const s = this.state;
    const step = 'step' in s ? this.script.steps[s.step] : undefined;
    switch (s.kind) {
      case 'starting':
        return { clock: 'normal', card: undefined, show: [] };
      case 'card':
        return {
          clock: this.latest?.phase === 'assault' ? 'held' : 'normal',
          card: step && this.card(s.step, step, s.problem),
          show: step?.show ?? [],
        };
      case 'sent':
        return { clock: 'normal', card: undefined, show: [] };
      case 'waiting':
        return { clock: step?.then?.pace === 'player' ? 'player' : 'fast', card: undefined, show: [] };
      case 'watching':
        return { clock: this.options.fastWatch ? 'fast' : 'normal', card: undefined, show: [] };
      case 'toDebrief':
      case 'done':
        return { clock: 'player', card: undefined, show: [] };
    }
  }

  private card(index: number, step: Step, problem: string | undefined): TutorialCard {
    const act = step.act;
    return {
      id: step.id,
      text: step.text,
      n: index + 1,
      of: this.script.steps.length,
      act: act.kind,
      problem,
      lock: act.kind === 'do' && act.others === 'drop' ? 'locked' : 'open',
    };
  }

  /** The step's act is done (with the order the sim took): its wait, or the next card. */
  private acted(index: number, order: Order | undefined): void {
    const then = this.script.steps[index]?.then;
    if (then && this.latest) this.state = { kind: 'waiting', step: index, order, since: this.latest.tick };
    else this.enter(index + 1);
  }

  private watch(index: number): void {
    const watch = this.script.steps[index]?.then?.watch ?? 0;
    if (watch > 0 && this.latest) this.state = { kind: 'watching', step: index, until: this.latest.tick + watch * TICKS_PER_SECOND };
    else this.enter(index + 1);
  }

  /** The card of step `index`, or the first after it whose `when` holds now; a debrief card
   * waits for the battle's end. */
  private enter(index: number): void {
    const steps = this.script.steps;
    const facts = this.latest;
    let i = index;
    while (i < steps.length) {
      const when = steps[i]?.when;
      if (!when || (facts && holds(when, facts, { order: undefined }))) break;
      i++;
    }
    const step = steps[i];
    if (!step) this.state = { kind: 'done' };
    else if (step.stage === 'debrief' && facts?.phase !== 'resolved') this.state = { kind: 'toDebrief', step: i };
    else this.state = { kind: 'card', step: i, problem: undefined };
  }
}
