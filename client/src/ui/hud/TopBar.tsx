import { useEffect, useRef, useState } from 'react';
import { FAST_FORWARD, SPEEDS, type Speed } from '../../bridge/protocol';
import { KEYS } from '../../state/keys';
import { type CommandInfo, type MissionView, useViewModel } from '../../state/store';
import { clockText, count, countdownText, wavesText } from '../format';
import { Button } from '../kit/Button';
import { Meter } from '../kit/Meter';
import { Pips } from '../kit/Pips';

/** How long the momentum reads ▲ after it rose, ms. */
const RISING_MS = 1500;

const SPEED_LABELS: Record<Speed, string> = { 0.5: '½×', 1: '1×', 2: '2×', 4: '4×' };

/** The mission's steps, with the current one dark. */
const STEPS = ['Briefing', 'Prep', 'Assault', 'Debrief'] as const;

/** `+1 in 0:09`: game seconds to the next command point; none at the maximum or without
 * income. */
export function nextPointText(command: CommandInfo): string | undefined {
  if (command.every <= 0 || command.points >= command.max) return undefined;
  return `+1 in ${countdownText((1 - command.progress) * command.every)}`;
}

/** `08:42 left`, or `Assault 04:12` without an objective clock. */
export function timeText(mission: MissionView, secondsLeft: number | undefined): string {
  return secondsLeft === undefined ? `Assault ${clockText(mission.assaultSeconds)}` : `${clockText(secondsLeft)} left`;
}

/** Whether `value` rose since the last render; true for `RISING_MS` after it did. */
function useRising(value: number): boolean {
  const last = useRef(value);
  const [rising, setRising] = useState(false);
  useEffect(() => {
    const rose = value > last.current;
    last.current = value;
    if (!rose) return undefined;
    setRising(true);
    const timer = setTimeout(() => setRising(false), RISING_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return rising;
}

function Steps({ current }: { current: (typeof STEPS)[number] }) {
  return (
    <nav className="steps" aria-label="Mission steps">
      {STEPS.map((step, i) => (
        <span key={step} className="step-wrap">
          {i > 0 && <span className="step-sep">›</span>}
          <span className={step === current ? 'step current' : 'step'} aria-current={step === current ? 'step' : undefined}>
            {step}
          </span>
        </span>
      ))}
    </nav>
  );
}

function Momentum({ momentum }: { momentum: number }) {
  const rising = useRising(momentum);
  const percent = Math.round(momentum * 100);
  return (
    <span className={rising ? 'momentum rising' : 'momentum'} data-testid="momentum" data-momentum={percent}>
      <span className="muted wide-only">Momentum</span>
      <Meter label="Enemy momentum" value={momentum} tone="att" width={96} />
      <span className="momentum-value">
        {percent}%{rising ? ' ▲' : ''}
      </span>
    </span>
  );
}

function SectorStrip() {
  const sectors = useViewModel((vm) => vm.sectors);
  const player = useViewModel((vm) => (vm.view.kind === 'side' ? vm.view.side : 'defender'));
  if (sectors.length === 0) return null;
  const held = sectors.filter((s) => s.holder === player).length;
  return (
    <span className="sector-strip" data-testid="sectors-held" data-held={held} data-tutorial="sectors">
      <span className="squares" role="img" aria-label="Sectors held">
        {sectors.map((s) => (
          <span key={s.name} title={s.name} className={`square ${s.contested ? 'contested' : s.holder}`} />
        ))}
      </span>
      <span className="muted">
        {held} of {sectors.length} held
      </span>
    </span>
  );
}

function AssaultCenter({ mission }: { mission: MissionView }) {
  const secondsLeft = useViewModel((vm) => vm.objective?.secondsLeft);
  const waves = wavesText(mission.waves);
  return (
    <div className="top-center">
      <span className="clock tabular" data-testid="assault-clock" data-tutorial="clock">
        {timeText(mission, secondsLeft)}
      </span>
      {waves && (
        <>
          <span className="sep" />
          <span className="waves muted">
            <span className="wide-only">Wave </span>
            <b>{waves}</b>
          </span>
        </>
      )}
      <span className="sep" />
      <SectorStrip />
      <span className="sep" />
      <Momentum momentum={mission.momentum} />
    </div>
  );
}

function CommandPoints() {
  const command = useViewModel((vm) => vm.command);
  if (command.max === 0) return null;
  const next = nextPointText(command);
  return (
    <span className="command-points" data-tutorial="points">
      <span className="wide-only">
        <Pips label={`${command.points} of ${command.max} command points`} count={command.max} filled={command.points} tone="cp" shape="cp" />
      </span>
      <b className="tabular">{command.points}/{command.max} CP</b>
      {next && <span className="muted tabular">{next}</span>}
    </span>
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
  onStart?: () => void;
  onSpeed?: (speed: Speed) => void;
  onMenu?: () => void;
};

/** The 36 px bar across the top: the game, map and mission on the left; the steps (briefing,
 * prep) or the assault's clock, waves, sectors and momentum in the middle; the budget and
 * Start (prep) or the command points and speed (assault), and Menu, on the right. */
export function TopBar({ step, onStart, onSpeed, onMenu }: TopBarProps) {
  const mission = useViewModel((vm) => vm.mission);
  const mapName = useViewModel((vm) => (vm.sim.kind === 'running' ? vm.sim.mapName : ''));
  const name = useViewModel((vm) => vm.briefing?.name);
  const phase = step === 'briefing' ? 'briefing' : mission?.phase;
  return (
    <header className="top-bar" data-testid="top-bar" data-hud-panel="Top bar" data-zones={mission?.zones}>
      <div className="top-left">
        <span className="brand">ZeroLine</span>
        <span className="sep" />
        <span className="where">
          <b>{mapName}</b>
          {name && name !== mapName && <span className="muted"> · {name}</span>}
        </span>
      </div>
      {phase === 'briefing' && <Steps current="Briefing" />}
      {phase === 'prep' && <Steps current="Prep" />}
      {phase === 'assault' && mission && <AssaultCenter mission={mission} />}
      <div className="top-right">
        {phase === 'prep' && mission && (
          <>
            <span className="budget" data-testid="budget" data-budget={mission.budget} data-zones={mission.zones} data-tutorial="budget">
              <span className="muted wide-only">Budget</span>
              <Meter label="Budget left" value={mission.total > 0 ? mission.budget / mission.total : 0} tone="def" width={120} />
              <span className="tabular">
                <b>{count(mission.budget)}</b>
                <span className="muted"> of {count(mission.total)} left</span>
              </span>
            </span>
            <Button variant="primary" keyHint={KEYS.startAssault} onClick={onStart} data-tutorial="start">
              Start the assault
            </Button>
          </>
        )}
        {phase === 'assault' && (
          <>
            <CommandPoints />
            <span className="sep" />
            {onSpeed && <SpeedControl onSpeed={onSpeed} />}
          </>
        )}
        {onMenu && (
          <Button keyHint={KEYS.menu} onClick={onMenu} className="menu-button">
            Menu
          </Button>
        )}
      </div>
    </header>
  );
}
