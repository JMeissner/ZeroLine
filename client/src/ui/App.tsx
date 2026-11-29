import type { Speed } from '../bridge/protocol';
import { SimStatusBadge } from './SimStatusBadge';
import { SpeedControl } from './SpeedControl';

export type AppProps = {
  /** Asks the simulation host for a new speed. Wired in app/. */
  onSpeed: (speed: Speed) => void;
};

/** The HTML UI on top of the battlefield. */
export function App({ onSpeed }: AppProps) {
  return (
    <>
      <SpeedControl onSpeed={onSpeed} />
      <SimStatusBadge />
    </>
  );
}
