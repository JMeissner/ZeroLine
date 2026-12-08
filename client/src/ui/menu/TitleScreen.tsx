import { KEYS } from '../../state/keys';
import { useViewModel } from '../../state/store';
import { Kbd } from '../kit/Kbd';
import { Logo } from '../kit/Logo';
import { TIER_NAMES } from '../kit/Medal';
import { Backdrop } from './Backdrop';

export type TitleScreenProps = {
  onContinue: () => void;
  onTutorial: () => void;
  onMissions: () => void;
  onSettings: () => void;
  onQuit: () => void;
};

/** The build line under the caption. */
const BUILD = 'Early build · M11';

function MenuItem({ label, keyHint, onClick, primary, sub }: { label: string; keyHint: string; onClick: () => void; primary: boolean; sub?: string }) {
  return (
    <button type="button" className={primary ? 'menu-item primary' : 'menu-item'} onClick={onClick}>
      <span className="menu-label">{label}</span>
      <Kbd>{keyHint}</Kbd>
      {sub && <span className="menu-sub">{sub}</span>}
    </button>
  );
}

/** The title: a white arrow over the backdrop (a blue one behind it, like the top bar's
 * chevrons) with the logo, the name, the tagline, and the menu (Continue with a battle left
 * paused, the Tutorial on River town, Missions, Settings, and Quit on the desktop).
 * Until the tutorial is finished it comes first, marked as the place to start. */
export function TitleScreen({ onContinue, onTutorial, onMissions, onSettings, onQuit }: TitleScreenProps) {
  const title = useViewModel((vm) => vm.title);
  const offered = useViewModel((vm) => vm.tutorialNext !== undefined);
  const fresh = useViewModel((vm) => vm.tutorialNext !== undefined && vm.tutorialProgress === 'new');
  const suspended = useViewModel((vm) => vm.suspended);
  const card = useViewModel((vm) => vm.missions.find((m) => m.id === vm.suspended));
  const phase = useViewModel((vm) => vm.mission?.phase);
  const best = useViewModel((vm) => (vm.suspended === undefined ? undefined : vm.best[vm.suspended]));
  const where = [card ? `${card.map} · ${card.name}` : suspended, phase === 'prep' ? 'prep' : phase === 'assault' ? 'assault' : undefined]
    .filter(Boolean)
    .join(' · ');
  return (
    <div className="title-screen" data-testid="title">
      <Backdrop />
      <div className="title-arrow" aria-hidden="true" />
      <div className="title-panel">
        <div className="title-head">
          <span className="title-mark">
            <Logo height={30} />
            <h1>ZeroLine</h1>
          </span>
          <p className="tagline">{title.tagline}</p>
        </div>
        <nav className="title-menu" aria-label="Main menu">
          {suspended !== undefined && (
            <button type="button" className="menu-item primary continue" onClick={onContinue}>
              <span className="menu-label">Continue</span>
              <Kbd>{KEYS.continue}</Kbd>
              <span className="menu-sub">
                {where}
                {best && ` · best medal ${TIER_NAMES[best]}`}
              </span>
            </button>
          )}
          {fresh && <MenuItem label="Tutorial" keyHint={KEYS.tutorial} onClick={onTutorial} primary={suspended === undefined} sub="Start here" />}
          <MenuItem label="Missions" keyHint={KEYS.missions} onClick={onMissions} primary={suspended === undefined && !fresh} />
          {offered && !fresh && <MenuItem label="Tutorial" keyHint={KEYS.tutorial} onClick={onTutorial} primary={false} />}
          <MenuItem label="Settings" keyHint={KEYS.settings} onClick={onSettings} primary={false} />
          {title.platform === 'desktop' && <MenuItem label="Quit" keyHint={KEYS.quit} onClick={onQuit} primary={false} />}
        </nav>
      </div>
      <div className="title-caption">
        {title.backdrop.caption && <span>{title.backdrop.caption}</span>}
        <span className="build">{BUILD}</span>
      </div>
    </div>
  );
}
