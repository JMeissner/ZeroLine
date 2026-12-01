import { KEYS } from '../../state/keys';
import { useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { RadioLines } from './RadioHandset';

export type RadioLogProps = { onClose: () => void };

/** Every radio line of the battle, newest first, over the running battle (Tab). */
export function RadioLog({ onClose }: RadioLogProps) {
  const radio = useViewModel((vm) => vm.radio);
  return (
    <div className="scrim" onClick={onClose}>
      <section className="panel modal radio-log" aria-label="Radio log" data-testid="radio-log" onClick={(e) => e.stopPropagation()}>
        <h2>Radio log</h2>
        {radio.length === 0 ? <p className="muted">Nothing on the net yet.</p> : <RadioLines lines={radio} fresh={undefined} />}
        <div className="modal-actions">
          <Button keyHint={KEYS.radioLog} onClick={onClose}>
            Close
          </Button>
        </div>
      </section>
    </div>
  );
}
