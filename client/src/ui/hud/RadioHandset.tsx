import { type RefObject, useEffect, useRef, useState } from 'react';
import type { IntelView } from '../../bridge/snapshot';
import { KEYS } from '../../state/keys';
import { RADIO_LENGTH, type RadioLine, useViewModel } from '../../state/store';
import { clockText } from '../format';
import { Icon } from '../kit/Icon';
import { Kbd } from '../kit/Kbd';
import { Panel } from '../kit/Panel';
import { BARS, type Burst, live, type Net, spectrum } from './radioSpectrum';

/** How long the newest hostile report stays highlighted, ms. */
export const RADIO_HIGHLIGHT_MS = 4000;
/** The strip's frame time, ms, and its bars' full height, px. */
const FRAME_MS = 80;
const BAR_HEIGHT = 64;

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

/** The net a radio line comes in on. */
function netOf(line: RadioLine): Net {
  return line.kind === 'news' ? 'own' : 'hostile';
}

/** The lines heard since the strip appeared, as bursts on their nets (one per net when
 * several come in at once). Lines already on the radio when it appears make no burst. */
function useBursts(radio: readonly RadioLine[]): RefObject<Burst[]> {
  const bursts = useRef<Burst[]>([]);
  const heard = useRef(radio[0]?.id ?? 0);
  useEffect(() => {
    const now = performance.now();
    const nets = new Set(radio.filter((line) => line.id > heard.current).map(netOf));
    heard.current = Math.max(heard.current, radio[0]?.id ?? 0);
    if (nets.size === 0) return;
    bursts.current = [...live(bursts.current, now).filter((b) => !nets.has(b.net)), ...[...nets].map((net) => ({ net, start: now }))];
  }, [radio]);
  return bursts;
}

/** Draws the strip's frames straight into the bars, a dozen a second (static looks right
 * stepped, and React stays out of the loop). */
function useStatic(bars: RefObject<(HTMLSpanElement | null)[]>, bursts: RefObject<Burst[]>) {
  useEffect(() => {
    if (typeof requestAnimationFrame !== 'function') return undefined;
    let frame = 0;
    let last = -Infinity;
    const draw = (now: number) => {
      frame = requestAnimationFrame(draw);
      if (now - last < FRAME_MS) return;
      last = now;
      bursts.current = live(bursts.current, now);
      spectrum(bursts.current, now, Math.random).forEach(({ level, net }, i) => {
        const bar = bars.current[i];
        if (!bar) return;
        bar.style.height = `${Math.round(level * BAR_HEIGHT)}px`;
        bar.className = `bar bar-${net}`;
      });
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [bars, bursts]);
}

/** The tuning strip: grey static over a grid, a blue burst on the own net and a red one on
 * the hostile net when a line comes in, and the tuned channel as a dashed line. */
function TuningStrip({ radio }: { radio: readonly RadioLine[] }) {
  const bars = useRef<(HTMLSpanElement | null)[]>([]);
  const bursts = useBursts(radio);
  useStatic(bars, bursts);
  return (
    <div className="tuning" aria-hidden="true">
      <div className="tuning-bars">
        {Array.from({ length: BARS }, (_, i) => (
          <span
            key={i}
            ref={(el) => {
              bars.current[i] = el;
            }}
            className="bar bar-none"
          />
        ))}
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
    <Panel label="Radio" className="radio" data-testid="radio" data-intel={intelKey(intel)} data-tutorial="radio">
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
      <TuningStrip radio={radio} />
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
