import { useViewModel } from '../../state/store';

/** In the assault, above the ability bar: why the last order was refused, for a few
 * seconds. */
export function Toast() {
  const notice = useViewModel((vm) => vm.notice);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (phase !== 'assault' || !notice) return null;
  return (
    <div className="toast" role="status" data-testid="toast">
      {notice}
    </div>
  );
}
