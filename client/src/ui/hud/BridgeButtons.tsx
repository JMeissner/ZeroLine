import { useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { project } from '../project';
import { useScreen } from '../useScreen';

export type BridgeButtonsProps = {
  /** Blows a wired bridge. Wired in app/. */
  onBlow: (bridge: number) => void;
};

/** In the assault, on the map: Blow just above each wired bridge on the screen. */
export function BridgeButtons({ onBlow }: BridgeButtonsProps) {
  const charges = useViewModel((vm) => vm.objective?.charges);
  const camera = useViewModel((vm) => vm.camera);
  const screen = useScreen();
  if (!charges || !camera) return null;
  return (
    <div className="bridge-buttons">
      {charges.map((c) => {
        if (c.state !== 'wired') return null;
        const at = project(c.at, camera, screen);
        if (!at) return null;
        return (
          <Button
            key={c.bridge}
            variant="primary"
            className="small bridge-blow"
            style={{ left: at.x, top: at.y }}
            aria-label={`Blow ${c.name}`}
            data-testid="bridge-blow"
            data-tutorial="blow"
            onClick={() => onBlow(c.bridge)}
          >
            Blow
          </Button>
        );
      })}
    </div>
  );
}
