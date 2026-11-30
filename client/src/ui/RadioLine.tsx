import { useEffect, useState } from 'react';
import type { IntelView } from '../bridge/snapshot';
import { useViewModel } from '../state/store';
import { clockText } from './AssaultBar';

/** The intel the map's arrow is drawn from, as `massing:4`, `attacking:4` or `quiet` (for
 * the e2e tests). */
function intelKey(intel: IntelView): string {
  return intel.kind === 'quiet' ? 'quiet' : `${intel.kind}:${intel.sector}`;
}

/** How long a new report stays highlighted, ms. */
export const RADIO_HIGHLIGHT_MS = 4000;

/** Whether the report with `id` came in the last `RADIO_HIGHLIGHT_MS`. */
function useFresh(id: number | undefined): boolean {
  /** The report whose highlight has run out. */
  const [expired, setExpired] = useState<number | undefined>(undefined);
  useEffect(() => {
    if (id === undefined) return undefined;
    const timer = setTimeout(() => setExpired(id), RADIO_HIGHLIGHT_MS);
    return () => clearTimeout(timer);
  }, [id]);
  return id !== undefined && expired !== id;
}

/** The enemy commander's radio chatter, below the assault bar: the last report, newest
 * first (`02:14 Enemy armor massing opposite Old town`), highlighted for a few seconds;
 * the two before it dimmed underneath. */
export function RadioLine() {
  const radio = useViewModel((vm) => vm.radio);
  const intel = useViewModel((vm) => vm.intel);
  const phase = useViewModel((vm) => vm.mission?.phase);
  const fresh = useFresh(radio[0]?.id);
  if (phase !== 'assault' || radio.length === 0) return null;
  return (
    <ol className="radio-line" data-testid="radio" aria-label="Radio" data-intel={intelKey(intel)}>
      {radio.map((r, i) => (
        <li key={r.id} className={i === 0 ? (fresh ? 'radio-report fresh' : 'radio-report') : 'radio-report older'}>
          <span className="radio-time">{clockText(r.at)}</span> {r.text}
        </li>
      ))}
    </ol>
  );
}
