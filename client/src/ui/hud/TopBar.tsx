import { FAST_FORWARD, SPEEDS, type Speed } from '../../bridge/protocol';
import { KEYS } from '../../state/keys';
import { type MissionView, useViewModel } from '../../state/store';
import { clockText, count, wavesText } from '../format';
import { Button } from '../kit/Button';
import { Icon } from '../kit/Icon';
import { Crumbs } from '../kit/Crumbs';
import { Meter } from '../kit/Meter';

const SPEED_LABELS: Record<Speed, string> = { 0.5: '½×', 1: '1×', 2: '2×', 4: '4×' };

/** The step the bar's middle chevron names. */
type Step = 'Briefing' | 'Prep' | 'Assault';

/** `08:42 left`, or `Assault 04:12` without an objective clock. */
export function timeText(mission: MissionView, secondsLeft: number | undefined): string {
  return secondsLeft === undefined ? `Assault ${clockText(mission.assaultSeconds)}` : `${clockText(secondsLeft)} left`;
}

/** The bar's left end: the game, the step it's on, and the map and mission. */
function Where({ step }: { step: Step }) {
  const mapName = useViewModel((vm) => (vm.sim.kind === 'running' ? vm.sim.mapName : ''));
  const name = useViewModel((vm) => vm.briefing?.name);
  const where = mapName ? (
    <>
      <b>{mapName}</b>
      {name && name !== mapName && <span className="wider-only"> · {name}</span>}
    </>
  ) : undefined;
  return <Crumbs step={step} where={where} />;
}

/** Prep's tab: the budget left of the budget, as a meter and in numbers. */
function BudgetTab({ mission }: { mission: MissionView }) {
  return (
    <div className="top-tab">
      <span className="budget" data-testid="budget" data-budget={mission.budget} data-zones={mission.zones} data-tutorial="budget">
        <span className="tab-label">Budget</span>
        <Meter label="Budget left" value={mission.total > 0 ? mission.budget / mission.total : 0} tone="def" width={120} />
        <span className="tabular">
          <b className="tab-big">{count(mission.budget)}</b>
          <span className="muted"> of {count(mission.total)} left</span>
        </span>
      </span>
      <span className="muted wide-only">The clock starts with the assault</span>
    </div>
  );
}

/** The assault's tab: the clock, how much of the objective's time has passed, and the waves. */
function ClockTab({ mission }: { mission: MissionView }) {
  const secondsLeft = useViewModel((vm) => vm.objective?.secondsLeft);
  const waves = wavesText(mission.waves);
  const length = secondsLeft === undefined ? 0 : mission.assaultSeconds + secondsLeft;
  return (
    <div className="top-tab">
      <Icon name="clock" size={16} />
      <span className="clock tabular" data-testid="assault-clock" data-tutorial="clock">
        {timeText(mission, secondsLeft)}
      </span>
      {length > 0 && <Meter label="Time held" value={mission.assaultSeconds / length} tone="def" width={120} className="clock-meter" />}
      {waves && (
        <>
          <span className="sep" />
          <span className="waves muted">
            <span className="wide-only">Wave </span>
            <b>{waves}</b>
          </span>
        </>
      )}
    </div>
  );
}

/** The speeds; while the tutorial runs the clock (a card is up, or it fast-forwards) they
 * do nothing, and fast-forward says so. */
function SpeedControl({ onSpeed }: { onSpeed: (speed: Speed) => void }) {
  const current = useViewModel((vm) => (vm.sim.kind === 'running' ? vm.sim.clock.speed : null));
  const tutorial = useViewModel((vm) => vm.tutorial);
  const owned = tutorial.kind === 'card' || (tutorial.kind === 'running' && tutorial.pace === 'fast');
  return (
    <span className="speed" role="group" aria-label="Speed" data-tutorial="speed">
      {current === FAST_FORWARD && <span className="fast-forward">Fast-forward</span>}
      {SPEEDS.map((speed) => (
        <button key={speed} type="button" aria-pressed={speed === current} disabled={current === null || owned} onClick={() => onSpeed(speed)}>
          {SPEED_LABELS[speed]}
        </button>
      ))}
    </span>
  );
}

export type TopBarProps = {
  /** Which step it's on: the briefing, or the battle (prep or the assault, as the
   * snapshot says). */
  step: 'briefing' | 'battle';
  onSpeed?: (speed: Speed) => void;
  onMenu?: () => void;
};

/** The bar across the top: chevrons for the game, the step and the map on the left; a tab
 * hanging from the middle with the budget (prep) or the clock and the waves (assault); the
 * speed (assault) and Menu on the right. Start the assault is the
 * prep screen's own button, bottom right. */
export function TopBar({ step, onSpeed, onMenu }: TopBarProps) {
  const mission = useViewModel((vm) => vm.mission);
  const phase = step === 'briefing' ? 'briefing' : mission?.phase;
  const current: Step = phase === 'assault' ? 'Assault' : phase === 'prep' ? 'Prep' : 'Briefing';
  return (
    <header className="top-bar" data-testid="top-bar" data-hud-panel="Top bar" data-zones={mission?.zones}>
      <Where step={current} />
      {phase === 'prep' && mission && <BudgetTab mission={mission} />}
      {phase === 'assault' && mission && <ClockTab mission={mission} />}
      <div className="top-right">
        {phase === 'assault' && onSpeed && <SpeedControl onSpeed={onSpeed} />}
        {onMenu && (
          <Button keyHint={KEYS.menu} onClick={onMenu} className="menu-button">
            Menu
          </Button>
        )}
      </div>
    </header>
  );
}
