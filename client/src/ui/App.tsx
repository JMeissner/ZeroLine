import type { Speed, View } from '../bridge/protocol';
import { type ToolChoice, useViewModel } from '../state/store';
import { AbilityBar } from './AbilityBar';
import { AssaultBar } from './AssaultBar';
import { DebugPanel } from './DebugPanel';
import { PrepPanel } from './PrepPanel';
import { RadioLine } from './RadioLine';
import { Briefing, Debrief, MissionList, ObjectivePanel } from './Screens';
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
  /** The screen flow (`app/flow.ts`). */
  onChoose: (mission: string) => void;
  onToPrep: () => void;
  onRetry: () => void;
  onMissions: () => void;
  /** Blows a wired bridge. */
  onBlow: (bridge: number) => void;
};

/** The HTML UI on top of the battlefield, by screen: the mission list, the briefing, the
 * battle (prep or the assault), the debrief. */
export function App(props: AppProps) {
  const screen = useViewModel((vm) => vm.screen);
  const { onSpeed, onTool, onView, onStart } = props;
  return (
    <>
      {screen.kind === 'missions' && <MissionList onChoose={props.onChoose} />}
      {screen.kind === 'briefing' && <Briefing onToPrep={props.onToPrep} onBack={props.onMissions} />}
      {screen.kind === 'battle' && (
        <>
          <PrepPanel onTool={onTool} onStart={onStart} />
          <ObjectivePanel onBlow={props.onBlow} />
          <AbilityBar onTool={onTool} />
        </>
      )}
      {screen.kind === 'debrief' && <Debrief onRetry={props.onRetry} onMissions={props.onMissions} />}
      {(screen.kind === 'battle' || screen.kind === 'debrief') && <DebugPanel onTool={onTool} onView={onView} />}
      {screen.kind === 'battle' && (
        <div className="bottom-right">
          <div className="assault-stack">
            <AssaultBar onRestart={props.onRetry} />
            <RadioLine />
          </div>
          <SpeedControl onSpeed={onSpeed} />
        </div>
      )}
      <SimStatusBadge />
    </>
  );
}
