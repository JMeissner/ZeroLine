import { KEYS } from '../../state/keys';
import { useViewModel } from '../../state/store';
import { Button } from '../kit/Button';

export type PauseMenuProps = {
  onResume: () => void;
  onRestart: () => void;
  onSettings: () => void;
  onQuitToMissions: () => void;
  onQuitToTitle: () => void;
};

/** The pause menu (Esc or Menu): the battle stands still behind it. Quit to title keeps it
 * for Continue; Quit to missions doesn't. Over the tutorial: Resume, Restart tutorial and
 * Quit to title, which keeps nothing. */
export function PauseMenu({ onResume, onRestart, onSettings, onQuitToMissions, onQuitToTitle }: PauseMenuProps) {
  const tutorial = useViewModel((vm) => vm.screen.kind === 'battle' && vm.screen.mode === 'tutorial');
  if (tutorial) {
    return (
      <div className="scrim">
        <section className="panel modal pause-menu" aria-label="Paused" data-testid="pause-menu">
          <h2>Paused</h2>
          <div className="modal-list">
            <Button variant="primary" keyHint={KEYS.resume} onClick={onResume}>
              Resume
            </Button>
            <Button keyHint={KEYS.restart} onClick={onRestart}>
              Restart tutorial
            </Button>
            <Button onClick={onQuitToTitle}>Quit to title</Button>
          </div>
        </section>
      </div>
    );
  }
  return (
    <div className="scrim">
      <section className="panel modal pause-menu" aria-label="Paused" data-testid="pause-menu">
        <h2>Paused</h2>
        <div className="modal-list">
          <Button variant="primary" keyHint={KEYS.resume} onClick={onResume}>
            Resume
          </Button>
          <Button keyHint={KEYS.restart} onClick={onRestart}>
            Restart
          </Button>
          <Button onClick={onSettings}>Settings</Button>
          <Button onClick={onQuitToMissions}>Quit to missions</Button>
          <Button onClick={onQuitToTitle}>Quit to title</Button>
        </div>
      </section>
    </div>
  );
}
