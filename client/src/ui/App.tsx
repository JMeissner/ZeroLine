import type { Speed, View } from '../bridge/protocol';
import type { ToolChoice } from '../state/store';
import { AbilityBar } from './AbilityBar';
import { AssaultBar } from './AssaultBar';
import { DebugPanel } from './DebugPanel';
import { PrepPanel } from './PrepPanel';
import { RadioLine } from './RadioLine';
import { SimStatusBadge } from './SimStatusBadge';
import { SpeedControl } from './SpeedControl';

export type AppProps = {
  /** Asks the simulation host for a new speed. Wired in app/. */
  onSpeed: (speed: Speed) => void;
  /** Picks a tool. Wired in app/. */
  onTool: (tool: ToolChoice) => void;
  /** Picks whose picture the battlefield shows. Wired in app/. */
  onView: (view: View) => void;
  /** Ends prep: the attack comes. Wired in app/. */
  onStart: () => void;
};

/** The HTML UI on top of the battlefield. */
export function App({ onSpeed, onTool, onView, onStart }: AppProps) {
  return (
    <>
      <PrepPanel onTool={onTool} onStart={onStart} />
      <DebugPanel onTool={onTool} onView={onView} />
      <AbilityBar onTool={onTool} />
      <div className="bottom-right">
        <div className="assault-stack">
          <AssaultBar />
          <RadioLine />
        </div>
        <SpeedControl onSpeed={onSpeed} />
      </div>
      <SimStatusBadge />
    </>
  );
}
