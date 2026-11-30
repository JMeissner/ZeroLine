import { useEffect, useRef, useState } from 'react';
import type { WavesInfo } from '../state/store';
import { useViewModel } from '../state/store';

/** How long the momentum meter pulses after momentum rises, ms. */
const PULSE_MS = 1500;

/** `02:31`: minutes and seconds. */
export function clockText(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}

/** `0:48`: a short countdown. */
export function countdownText(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** `Wave 2/4 · next 0:48`, `Wave 4/4`, or nothing for a battle without waves. */
export function wavesText(waves: WavesInfo): string | undefined {
  if (waves.total === 0) return undefined;
  const next = waves.nextSeconds === undefined ? '' : ` · next ${countdownText(waves.nextSeconds)}`;
  return `Wave ${waves.arrived}/${waves.total}${next}`;
}

/** Whether `value` rose since the last render; true for `PULSE_MS` after it did. */
function useRising(value: number): boolean {
  const last = useRef(value);
  const [rising, setRising] = useState(false);
  useEffect(() => {
    const rose = value > last.current;
    last.current = value;
    if (!rose) return undefined;
    setRising(true);
    const timer = setTimeout(() => setRising(false), PULSE_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return rising;
}

/** The attacker's momentum: a short bar that pulses when it rises. */
function MomentumMeter({ momentum }: { momentum: number }) {
  const rising = useRising(momentum);
  const percent = Math.round(momentum * 100);
  return (
    <span className={rising ? 'momentum rising' : 'momentum'} data-testid="momentum" data-momentum={percent}>
      <span className="momentum-label">Momentum</span>
      <span className="momentum-bar" role="meter" aria-label="Momentum" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
        <span className="momentum-fill" style={{ width: `${percent}%` }} />
      </span>
    </span>
  );
}

export type AssaultBarProps = {
  /** Starts the mission again in prep, with the defense standing at the assault's start.
   * Only for a mission with an objective. Wired in app/. */
  onRestart?: () => void;
};

/** In the assault: how long it's been going, the waves and the countdown to the next (it
 * jumps when a sector falls), the momentum meter, Restart; and why the last order was
 * refused, or news of the front. */
export function AssaultBar({ onRestart }: AssaultBarProps = {}) {
  const restartable = useViewModel((vm) => vm.objective !== undefined);
  const mission = useViewModel((vm) => vm.mission);
  const notice = useViewModel((vm) => vm.notice);
  const news = useViewModel((vm) => vm.news);
  if (mission?.phase !== 'assault') return null;
  const waves = wavesText(mission.waves);
  return (
    <div className="assault-bar" data-testid="assault-bar">
      <span data-testid="assault-clock">
        {`Assault ${clockText(mission.assaultSeconds)}`}
        {waves && ` · ${waves}`}
      </span>
      <MomentumMeter momentum={mission.momentum} />
      {restartable && onRestart && (
        <button type="button" className="restart" onClick={onRestart}>
          Restart
        </button>
      )}
      {notice ? (
        <span className="notice refused">{notice}</span>
      ) : (
        news && (
          <span className="notice news" data-testid="news">
            {news}
          </span>
        )
      )}
    </div>
  );
}
