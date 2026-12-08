import { KEYS } from '../state/keys';
import { useViewModel } from '../state/store';
import { count } from './format';
import { Button } from './kit/Button';
import { TopBar } from './hud/TopBar';

export type BriefingProps = {
  onToPrep: () => void;
  onBack: () => void;
};

/** The briefing (plan M11.1, Decision 5): the battlefield behind, with the sectors to keep,
 * the bridges to blow and the enemy's approaches drawn on it, and a column on the left in the
 * title's style: the mission, its question and brief, the objective, and the facts. */
export function Briefing({ onToPrep, onBack }: BriefingProps) {
  const briefing = useViewModel((vm) => vm.briefing);
  const running = useViewModel((vm) => vm.sim.kind === 'running');
  const card = useViewModel((vm) => {
    const screen = vm.screen;
    return screen.kind === 'briefing' ? vm.missions.find((m) => m.id === screen.mission) : undefined;
  });
  if (!briefing) return null;
  return (
    <div className="briefing-screen">
      <TopBar step="briefing" />
      <div className="briefing-veil" aria-hidden="true" />
      <section className="briefing" data-testid="briefing" aria-label="Briefing">
        <span className="muted">{card ? `Mission ${card.n} · ${card.map}` : 'Mission'}</span>
        <h1>{briefing.name}</h1>
        {card && <p className="question">{card.question}</p>}
        {briefing.text && <p className="brief">{briefing.text}</p>}
        <p className="objective-line" data-testid="briefing-objective">
          {briefing.objective}
        </p>
        <dl>
          {card && (
            <>
              <dt>Length</dt>
              <dd>{card.length}</dd>
            </>
          )}
          <dt>Budget</dt>
          <dd>{count(briefing.budget)}</dd>
          <dt>Enemy</dt>
          <dd>{card ? card.enemy : briefing.enemy}</dd>
          {briefing.abilities.length > 0 && (
            <>
              <dt>Support</dt>
              <dd>{briefing.abilities.join(' · ')}</dd>
            </>
          )}
        </dl>
        <div className="briefing-actions">
          <Button variant="primary" className="btn-chevron" keyHint={KEYS.toPrep} disabled={!running} onClick={onToPrep}>
            To prep
          </Button>
          <Button keyHint={KEYS.back} onClick={onBack}>
            Missions
          </Button>
        </div>
      </section>
    </div>
  );
}
