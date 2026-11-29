import type { Speed, View } from '../bridge/protocol';
import type { ToolChoice } from '../state/store';
import { DebugPanel } from './DebugPanel';
import { SimStatusBadge } from './SimStatusBadge';
import { SpeedControl } from './SpeedControl';

export type AppProps = {
  /** Asks the simulation host for a new speed. Wired in app/. */
  onSpeed: (speed: Speed) => void;
  /** Picks a tool. Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  /** Picks whose picture the battlefield shows. Wired in app/. */
  onView: (view: View) => void;
};

/** The HTML UI on top of the battlefield. */
export function App({ onSpeed, onTool, onView }: AppProps) {
  return (
    <>
      <DebugPanel onTool={onTool} onView={onView} />
      <SpeedControl onSpeed={onSpeed} />
      <SimStatusBadge />
    </>
  );
}
