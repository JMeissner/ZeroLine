import { useViewModel } from '../../state/store';
import { Button } from '../kit/Button';

/** The simulation failed: what it said, and the way back. */
export function ErrorScreen({ onBack }: { onBack: () => void }) {
  const message = useViewModel((vm) => (vm.sim.kind === 'failed' ? vm.sim.message : ''));
  return (
    <div className="page error-screen" data-testid="error">
      <h1>The battle couldn’t start</h1>
      <pre className="error-message">{message}</pre>
      <Button variant="primary" onClick={onBack}>
        Back to title
      </Button>
    </div>
  );
}
