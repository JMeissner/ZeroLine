import type { Speed } from '../bridge/protocol';
import type { ToolChoice } from '../state/store';
import { DebugPanel } from './DebugPanel';
import { SimStatusBadge } from './SimStatusBadge';
import { SpeedControl } from './SpeedControl';

export type AppProps = {
  /** Asks the simulation host for a new speed. Wired in app/. */
  onSpeed: (speed: Speed) => void;
  /** Picks a tool. Wired in app/. */
  onTool: (tool: ToolChoice) => void;
};

/** The HTML UI on top of the battlefield. */
export function App({ onSpeed, onTool }: AppProps) {
  return (
    <>
      <DebugPanel onTool={onTool} />
      <SpeedControl onSpeed={onSpeed} />
      <SimStatusBadge />
    </>
  );
}
