export type Tone = 'def' | 'att' | 'ink' | 'warn' | 'cp';

export type MeterProps = {
  label: string;
  /** 0–1. */
  value: number;
  tone: Tone;
  /** CSS width; the meter fills its container without one. */
  width?: number | string;
  className?: string;
};

/** A thin bar, filled to `value`, with its percentage as `aria-valuenow`. */
export function Meter({ label, value, tone, width, className }: MeterProps) {
  const percent = Math.round(Math.max(0, Math.min(1, value)) * 100);
  return (
    <span
      className={['meter', className].filter(Boolean).join(' ')}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      style={width === undefined ? undefined : { width }}
    >
      <span className={`meter-fill tone-${tone}`} style={{ width: `${percent}%` }} />
    </span>
  );
}
