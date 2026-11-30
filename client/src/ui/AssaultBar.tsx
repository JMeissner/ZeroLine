import { useViewModel } from '../state/store';

/** `02:31`: minutes and seconds. */
export function clockText(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}

/** In the assault: how long it's been going, next to the speed control; and why the last
 * order was refused. */
export function AssaultBar() {
  const mission = useViewModel((vm) => vm.mission);
  const notice = useViewModel((vm) => vm.notice);
  if (mission?.phase !== 'assault') return null;
  return (
    <div className="assault-bar" data-testid="assault-bar">
      <span>{`Assault ${clockText(mission.assaultSeconds)}`}</span>
      {notice && <span className="notice refused">{notice}</span>}
    </div>
  );
}
