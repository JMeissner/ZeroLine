import { useEffect, useState } from 'react';
import type { IntelView } from '../../bridge/snapshot';
import { KEYS } from '../../state/keys';
import { RADIO_LENGTH, type RadioLine, useViewModel } from '../../state/store';
import { clockText } from '../format';
import { Icon } from '../kit/Icon';
import { Kbd } from '../kit/Kbd';
import { Panel } from '../kit/Panel';

/** How long the newest hostile report stays highlighted, ms. */
export const RADIO_HIGHLIGHT_MS = 4000;
/** The tuning strip's bars, and where the own net's and the hostile peaks sit. */
const BARS = 80;
const OWN = 20;
const HOSTILE = 56;

/** The intel the map's arrow is drawn from, as `massing:4`, `attacking:4` or `quiet` (for
 * the e2e tests). */
function intelKey(intel: IntelView): string {
  return intel.kind === 'quiet' ? 'quiet' : `${intel.kind}:${intel.sector}`;
}

/** Whether the line with `id` came in the last `RADIO_HIGHLIGHT_MS`. */
function useFresh(id: number | undefined): boolean {
  const [expired, setExpired] = useState<number | undefined>(undefined);
  useEffect(() => {
    if (id === undefined) return undefined;
    const timer = setTimeout(() => setExpired(id), RADIO_HIGHLIGHT_MS);
    return () => clearTimeout(timer);
  }, [id]);
  return id !== undefined && expired !== id;
}

/** A bar's height (0–1) in the strip: a quiet floor, and a peak at each net. Fixed, so
 * every render draws the same strip. */
function barLevel(i: number): { level: number; net: 'own' | 'hostile' | 'none' } {
  const floor = 0.1 + ((i * 37) % 11) / 100;
  const own = 0.72 * Math.exp(-((i - OWN) ** 2) / 3.4);
  const hostile = 0.82 * Math.exp(-((i - HOSTILE) ** 2) / 4.5);
  if (own > floor && own > 0.16) return { level: own, net: 'own' };
  if (hostile > floor && hostile > 0.16) return { level: hostile, net: 'hostile' };
  return { level: floor, net: 'none' };
}

/** The tuning strip: decorative bars over a grid, the own net's peak in blue, a hostile peak
 * in red that jumps when a report comes in, and the tuned channel as a dashed line. */
function TuningStrip({ jump }: { jump: boolean }) {
  return (
    <div className={jump ? 'tuning jump' : 'tuning'} aria-hidden="true">
      <div className="tuning-bars">
        {Array.from({ length: BARS }, (_, i) => {
          const { level, net } = barLevel(i);
          return (
            <span
              key={i}
              className={`bar bar-${net}`}
              style={{ height: `${Math.round(level * 64)}px`, animationDelay: `-${((i * 53) % 17) / 10}s` }}
            />
          );
        })}
      </div>
      <span className="tuned" />
      <span className="tuning-label own">Alpha</span>
      <span className="tuning-label hostile">Hostile</span>
      <span className="tuning-scale">
        <span>46.0</span>
        <span className="tuned-scale">46.2</span>
        <span>46.4</span>
        <span>46.6</span>
        <span>46.8</span>
      </span>
    </div>
  );
}

export function RadioLines({ lines, fresh }: { lines: readonly RadioLine[]; fresh: number | undefined }) {
  return (
    <ol className="radio-lines">
      {lines.map((line, i) => (
        <li
          key={line.id}
          data-testid={line.kind === 'news' ? 'news' : undefined}
          className={['radio-line', line.id === fresh ? 'fresh' : '', i > 1 ? 'older' : ''].filter(Boolean).join(' ')}
        >
          <span className="radio-time tabular">{clockText(line.at)}</span>
          <span className={`dot dot-${line.kind === 'news' ? 'own' : 'enemy'}`} />
          <span className="radio-text">{line.text}</span>
        </li>
      ))}
    </ol>
  );
}

export type RadioHandsetProps = { onLog: () => void };

/** In the assault, bottom right (Idea 1): the radio as a handset. Its screen shows the last
 * four lines, newest first, with the newest hostile report highlighted for a few seconds and
 * the older two dimmed; Tab opens every line of the battle. */
export function RadioHandset({ onLog }: RadioHandsetProps) {
  const radio = useViewModel((vm) => vm.radio);
  const intel = useViewModel((vm) => vm.intel);
  const phase = useViewModel((vm) => vm.mission?.phase);
  const hostile = radio.find((r) => r.kind === 'enemy');
  const fresh = useFresh(hostile?.id);
  if (phase !== 'assault') return null;
  return (
    <Panel label="Radio" className="radio" data-testid="radio" data-intel={intelKey(intel)}>
      <div className="radio-head">
        <Icon name="radio" size={16} />
        <b>Radio</b>
        <span className="muted tabular">Ch 2 · 46.200</span>
        <span className="signal" role="img" aria-label="Signal 3 of 4">
          <span />
          <span />
          <span />
          <span className="off" />
        </span>
      </div>
      <TuningStrip jump={fresh} />
      {radio.length === 0 ? (
        <p className="radio-quiet muted">Nothing on the net yet.</p>
      ) : (
        <RadioLines lines={radio.slice(0, RADIO_LENGTH)} fresh={fresh ? hostile?.id : undefined} />
      )}
      <button type="button" className="radio-foot" onClick={onLog}>
        All reports <Kbd>{KEYS.radioLog}</Kbd>
      </button>
    </Panel>
  );
}
