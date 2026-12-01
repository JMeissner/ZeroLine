import type { Tone } from './Meter';

export type PipsProps = {
  label: string;
  /** How many pips in all, and how many filled. */
  count: number;
  filled: number;
  tone: Tone;
  /** Command points (tall pips) or a squad's soldiers (a row that fills its space). */
  shape: 'cp' | 'soldiers';
};

/** A row of pips: `filled` of `count` in the tone's color, the rest grey. */
export function Pips({ label, count, filled, tone, shape }: PipsProps) {
  return (
    <span className={`pips pips-${shape}`} role="img" aria-label={label}>
      {Array.from({ length: count }, (_, i) => (
        <span key={i} className={`pip ${i < filled ? `tone-${tone}` : 'tone-off'}`} />
      ))}
    </span>
  );
}
