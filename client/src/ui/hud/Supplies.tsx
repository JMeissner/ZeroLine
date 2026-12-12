import { useEffect, useRef, useState } from 'react';
import { useViewModel } from '../../state/store';
import { count } from '../format';
import { Icon } from '../kit/Icon';

/** How often the bounties earned since are shown, ms: one number for a whole barrage. */
const GAIN_MS = 1000;

/** What was earned in the last second that earned anything, and which one it was (so each
 * rises anew); none until the first. */
function useGain(earned: number): { amount: number; id: number } | undefined {
  const [gain, setGain] = useState<{ amount: number; id: number }>();
  const latest = useRef(earned);
  useEffect(() => {
    latest.current = earned;
  }, [earned]);
  useEffect(() => {
    let shown = latest.current;
    let id = 0;
    const timer = setInterval(() => {
      const amount = latest.current - shown;
      shown = latest.current;
      // A new battle starts again from 0.
      if (amount > 0) setGain({ amount, id: ++id });
      else if (amount < 0) setGain(undefined);
    }, GAIN_MS);
    return () => clearInterval(timer);
  }, []);
  return gain;
}

/** What's left to buy with, the bounties rising beside it: the line under the Recruit
 * panel's title, over the prices. */
export function Supplies() {
  const supplies = useViewModel((vm) => vm.supplies);
  const gain = useGain(supplies.earned);
  return (
    <span className="supplies" data-testid="supplies" data-left={supplies.left} data-tutorial="supplies" title={`Earned ${count(supplies.earned)}, spent ${count(supplies.spent)}`}>
      <Icon name="supplies" size={16} />
      <span className="muted">Supplies</span>
      <span className="supplies-gain tabular" aria-hidden="true">
        {gain && <span key={gain.id}>+{count(gain.amount)}</span>}
      </span>
      <b className="tabular">{count(supplies.left)}</b>
    </span>
  );
}
