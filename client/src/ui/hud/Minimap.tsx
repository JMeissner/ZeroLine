import { useViewModel } from '../../state/store';
import { Panel } from '../kit/Panel';
import { MapView, type Wash } from './MapView';

export type MinimapProps = {
  /** Moves the camera to a world point (m). Wired in app/. */
  onLook: (point: { x: number; y: number }) => void;
};

/** Top right, in prep and in the assault: the map with the sectors' holders, the sectors to
 * keep and the camera's view. A click or drag moves the camera there. */
export function Minimap({ onLook }: MinimapProps) {
  const picture = useViewModel((vm) => vm.picture);
  const sectors = useViewModel((vm) => vm.sectors);
  const keep = useViewModel((vm) => vm.mission?.keep ?? []);
  const view = useViewModel((vm) => vm.camera);
  const player = useViewModel((vm) => (vm.view.kind === 'side' ? vm.view.side : 'defender'));
  if (!picture) return null;
  const washes: Wash[] = sectors.map((s) => (s.contested ? 'contested' : s.holder !== player ? 'enemy' : 'none'));
  return (
    <Panel label="Minimap" className="minimap" data-testid="minimap">
      <MapView picture={picture} washes={washes} keep={keep} view={view} onLook={onLook} label="Minimap" />
    </Panel>
  );
}
