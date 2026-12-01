import { countdownText } from '../format';

const W = 560;
const H = 96;
const BASE = 80;
const TOP = 6;

/** The line's points: one per sample, over `length` s. */
export function momentumPath(samples: readonly number[], length: number): string {
  if (samples.length === 0) return '';
  const span = Math.max(1, length, samples.length - 1);
  return samples
    .map((v, i) => `${i === 0 ? 'M' : 'L'}${((i / span) * W).toFixed(1)},${(BASE - v * (BASE - TOP)).toFixed(1)}`)
    .join(' ');
}

export type MomentumChartProps = {
  /** Once per game second, 0–1. */
  samples: readonly number[];
  /** The assault's length, s. */
  length: number;
  /** When sectors broke, s: dashed rules. */
  breaks: readonly number[];
};

/** The attacker's momentum over the assault, in red, with a dashed rule at each break. */
export function MomentumChart({ samples, length, breaks }: MomentumChartProps) {
  const line = momentumPath(samples, length);
  const span = Math.max(1, length, samples.length - 1);
  const peak = Math.round(Math.max(0, ...samples) * 100);
  const marks = [0, span / 2, span];
  return (
    <figure className="momentum-chart">
      <figcaption>
        <b>Enemy momentum</b>
        <span className="muted">Jumps at each break</span>
      </figcaption>
      <svg width="100%" height={H} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={`Enemy momentum over the assault, peaking at ${peak} percent.`}>
        <path d={`M0,${BASE} L${W},${BASE}`} className="chart-base" />
        {line && <path d={`${line} L${W * Math.min(1, (samples.length - 1) / span)},${BASE} L0,${BASE} Z`} className="chart-area" />}
        {line && <path d={line} className="chart-line" vectorEffect="non-scaling-stroke" />}
        {breaks.map((s, i) => (
          <path key={i} d={`M${((s / span) * W).toFixed(1)},4 L${((s / span) * W).toFixed(1)},${BASE}`} className="chart-rule" vectorEffect="non-scaling-stroke" />
        ))}
      </svg>
      <div className="chart-axis muted tabular">
        {marks.map((s) => (
          <span key={s}>{countdownText(s)}</span>
        ))}
      </div>
    </figure>
  );
}
