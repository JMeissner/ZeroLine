import type { Speed, View } from '../bridge/protocol';
import { KEYS } from '../state/keys';
import { type MissionId, type Settings, type ToolChoice, useViewModel, type WorldRect } from '../state/store';
import { Briefing } from './Briefing';
import { DebriefScreen } from './debrief/DebriefScreen';
import { DebugPanel } from './DebugPanel';
import { Button } from './kit/Button';
import { Logo } from './kit/Logo';
import { AbilityBar } from './hud/AbilityBar';
import { BridgeButtons } from './hud/BridgeButtons';
import { BuildPanel } from './hud/BuildPanel';
import { FrameMeter } from './hud/FrameMeter';
import { HintBar } from './hud/HintBar';
import { IntelPanel } from './hud/IntelPanel';
import { Minimap } from './hud/Minimap';
import { MissionPanel } from './hud/MissionPanel';
import { PaletteCard } from './hud/PaletteCard';
import { RadioHandset } from './hud/RadioHandset';
import { RadioLog } from './hud/RadioLog';
import { RecruitPanel } from './hud/RecruitPanel';
import { SquadPanel } from './hud/SquadPanel';
import { Toast } from './hud/Toast';
import { TopBar } from './hud/TopBar';
import { ErrorScreen } from './menu/ErrorScreen';
import { MissionsScreen } from './menu/MissionsScreen';
import { PauseMenu } from './menu/PauseMenu';
import { SettingsPanel } from './menu/SettingsPanel';
import { TitleScreen } from './menu/TitleScreen';
import { SimStatusBadge } from './SimStatusBadge';
import { TutorialLayer } from './tutorial/TutorialLayer';

/** Everything the UI can ask for. Wired in app/: the screen flow, the tools, the sim. The UI
 * never changes game state itself. */
export type UiActions = {
  // Title and missions
  onContinue: () => void;
  onTutorial: () => void;
  onMissions: () => void;
  onSettings: () => void;
  onCloseSettings: () => void;
  onSettingsChange: (settings: Settings) => void;
  onQuit: () => void;
  onTitle: () => void;
  onChoose: (mission: MissionId) => void;
  /** Shows a mission's details on the list. */
  onHighlight: (mission: MissionId) => void;
  onRecover: () => void;
  // Briefing
  onToPrep: () => void;
  // Battle
  onPause: () => void;
  onResume: () => void;
  onRestart: () => void;
  onQuitToMissions: () => void;
  onQuitToTitle: () => void;
  onSpeed: (speed: Speed) => void;
  onTool: (tool: ToolChoice) => void;
  onView: (view: View) => void;
  onStart: () => void;
  onBlow: (bridge: number) => void;
  onLook: (point: { x: number; y: number }) => void;
  onHold: () => void;
  onArm: (order: 'advance' | 'assault') => void;
  /** Folds or unfolds the Recruit panel. */
  onRecruit: () => void;
  onLoadExample: () => void;
  onClear: () => void;
  onRadioLog: () => void;
  // Debrief
  onTryAgain: () => void;
  onChangeDefense: () => void;
  onFrame: (rect: WorldRect | undefined) => void;
  // The tutorial
  onTutorialNext: () => void;
  onTutorialLeave: () => void;
  /** After the tutorial: the mission it leads to. */
  onPlayNext: () => void;
};

/** The battle's HUD (plan M11.1, Decision 7): the top bar; in prep the build panel, the
 * hint bar and Start the assault; in the assault Blow at each wired bridge, the Recruit
 * panel and the selected squad down the left, and refusals and hints over the abilities; in
 * both the picked item's card and the minimap, with Intel under it in prep and the mission
 * and the radio in the assault. */
function BattleHud({ actions }: { actions: UiActions }) {
  const phase = useViewModel((vm) => vm.mission?.phase);
  return (
    <div className="hud" data-phase={phase}>
      <TopBar step="battle" onSpeed={actions.onSpeed} onMenu={actions.onPause} />
      {phase === 'prep' && (
        <>
          <BuildPanel onTool={actions.onTool} onLoadExample={actions.onLoadExample} onClear={actions.onClear} />
          <HintBar />
          <Button variant="primary" className="btn-chevron start-assault" keyHint={KEYS.startAssault} onClick={actions.onStart} data-tutorial="start">
            Start the assault
          </Button>
        </>
      )}
      {phase === 'assault' && (
        <>
          <BridgeButtons onBlow={actions.onBlow} />
          <div className="hud-left">
            <RecruitPanel onTool={actions.onTool} onToggle={actions.onRecruit} />
            <SquadPanel onHold={actions.onHold} onArm={actions.onArm} onTool={actions.onTool} />
          </div>
          <div className="hud-bottom">
            <Toast />
            <HintBar />
            <AbilityBar onTool={actions.onTool} />
          </div>
        </>
      )}
      <PaletteCard />
      {(phase === 'prep' || phase === 'assault') && (
        <div className="hud-right">
          <Minimap onLook={actions.onLook} />
          {phase === 'prep' && <IntelPanel />}
          {phase === 'assault' && (
            <>
              <MissionPanel onLook={actions.onLook} />
              <RadioHandset onLog={actions.onRadioLog} />
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** The HTML UI on top of the battlefield, by screen: the title, the missions, the briefing,
 * the battle (prep or the assault) with its overlays, the debrief; and the error page when
 * the sim fails. */
export function App({ actions }: { actions: UiActions }) {
  const screen = useViewModel((vm) => vm.screen);
  const failed = useViewModel((vm) => vm.sim.kind === 'failed');
  const debug = useViewModel((vm) => vm.debugPanel);
  const frameMeter = useViewModel((vm) => vm.settings.frameMeter);
  const settingsOver = (screen.kind === 'title' || screen.kind === 'battle') && screen.overlay === 'settings';
  return (
    <>
      {failed && screen.kind !== 'loading' && <ErrorScreen onBack={actions.onRecover} />}
      {!failed && (
        <>
          {screen.kind === 'loading' && (
            <div className="page loading-screen" data-testid="loading">
              <span className="loading-brand">
                <Logo height={40} />
                <span className="brand">ZeroLine</span>
              </span>
              <span className="muted">Loading…</span>
            </div>
          )}
          {screen.kind === 'title' && (
            <TitleScreen
              onContinue={actions.onContinue}
              onTutorial={actions.onTutorial}
              onMissions={actions.onMissions}
              onSettings={actions.onSettings}
              onQuit={actions.onQuit}
            />
          )}
          {screen.kind === 'missions' && <MissionsScreen onBack={actions.onTitle} onPlay={actions.onChoose} onHighlight={actions.onHighlight} />}
          {screen.kind === 'briefing' && <Briefing onToPrep={actions.onToPrep} onBack={actions.onMissions} />}
          {screen.kind === 'battle' && <BattleHud actions={actions} />}
          {screen.kind === 'battle' && screen.overlay === 'pause' && (
            <PauseMenu
              onResume={actions.onResume}
              onRestart={actions.onRestart}
              onSettings={actions.onSettings}
              onQuitToMissions={actions.onQuitToMissions}
              onQuitToTitle={actions.onQuitToTitle}
            />
          )}
          {screen.kind === 'battle' && screen.overlay === 'radioLog' && <RadioLog onClose={actions.onRadioLog} />}
          {settingsOver && <SettingsPanel onChange={actions.onSettingsChange} onBack={actions.onCloseSettings} />}
          {screen.kind === 'debrief' && (
            <DebriefScreen
              onTryAgain={actions.onTryAgain}
              onChangeDefense={actions.onChangeDefense}
              onMissions={actions.onMissions}
              onPlayNext={actions.onPlayNext}
              onFrame={actions.onFrame}
            />
          )}
          {((screen.kind === 'battle' && screen.overlay === 'none') || screen.kind === 'debrief') && (
            <TutorialLayer onNext={actions.onTutorialNext} onLeave={actions.onTutorialLeave} />
          )}
          {(screen.kind === 'battle' || screen.kind === 'debrief') && frameMeter === 'show' && <FrameMeter />}
          {(screen.kind === 'battle' || screen.kind === 'debrief') && debug === 'shown' && (
            <DebugPanel onTool={actions.onTool} onView={actions.onView} />
          )}
        </>
      )}
      <SimStatusBadge />
    </>
  );
}
