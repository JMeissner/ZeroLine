import { useViewModel } from '../state/store';
import { countdownText } from './AssaultBar';

const count = (n: number) => n.toLocaleString('en-US');

export type MissionListProps = {
  /** Opens a mission's briefing. Wired in app/. */
  onChoose: (mission: string) => void;
};

/** The missions, as cards: name and objective in one line. */
export function MissionList({ onChoose }: MissionListProps) {
  const missions = useViewModel((vm) => vm.missions);
  return (
    <div className="screen-panel mission-list" data-testid="missions">
      <h1>Missions</h1>
      {missions.map((m) => (
        <button key={m.id} type="button" className="mission-card" onClick={() => onChoose(m.id)}>
          <span className="mission-name">{m.name}</span>
          <span className="mission-objective">{m.objective}</span>
        </button>
      ))}
    </div>
  );
}

export type BriefingProps = {
  onToPrep: () => void;
  onBack: () => void;
};

/** The mission's name and text, the objective, the enemy, the budget and the abilities, over
 * the battlefield (the sectors to keep and the bridges to blow are marked on it). */
export function Briefing({ onToPrep, onBack }: BriefingProps) {
  const briefing = useViewModel((vm) => vm.briefing);
  const running = useViewModel((vm) => vm.sim.kind === 'running');
  if (!briefing) return null;
  return (
    <div className="screen-panel briefing" data-testid="briefing">
      <h1>{briefing.name}</h1>
      {briefing.text && <p>{briefing.text}</p>}
      <p className="objective-line" data-testid="briefing-objective">
        {briefing.objective}
      </p>
      <dl>
        <dt>Enemy</dt>
        <dd>{briefing.enemy}</dd>
        <dt>Budget</dt>
        <dd>{count(briefing.budget)}</dd>
        {briefing.abilities.length > 0 && (
          <>
            <dt>Support</dt>
            <dd>{briefing.abilities.join(' · ')}</dd>
          </>
        )}
      </dl>
      <div className="screen-buttons">
        <button type="button" onClick={onBack}>
          Missions
        </button>
        <button type="button" className="primary" disabled={!running} onClick={onToPrep}>
          To prep
        </button>
      </div>
    </div>
  );
}

export type DebriefProps = {
  onRetry: () => void;
  onMissions: () => void;
};

/** After the battle: the outcome and why, how it went, a win's score card; Retry and
 * Missions. Over the frozen field, with the fog lifted and the marks of what broke where. */
export function Debrief({ onRetry, onMissions }: DebriefProps) {
  const debrief = useViewModel((vm) => vm.debrief);
  if (!debrief) return null;
  return (
    <div className="screen-panel debrief" data-testid="debrief" data-outcome={debrief.outcome}>
      <h1 className={debrief.outcome} data-testid="debrief-title">
        {debrief.title}
      </h1>
      <h2>How it went</h2>
      {debrief.story.map((line) => (
        <p key={line}>{line}</p>
      ))}
      {debrief.card && (
        <table className="score-card" data-testid="score-card">
          <tbody>
            {debrief.card.map((t) => (
              <tr key={t.label}>
                <td>{t.label}</td>
                <td className="points">{count(t.points)}</td>
              </tr>
            ))}
            <tr className="total">
              <td>Score</td>
              <td className="points">{count(debrief.total ?? 0)}</td>
            </tr>
          </tbody>
        </table>
      )}
      <div className="screen-buttons">
        <button type="button" onClick={onMissions}>
          Missions
        </button>
        <button type="button" className="primary" onClick={onRetry}>
          Retry
        </button>
      </div>
    </div>
  );
}

const STATE_TEXT = { wired: 'wired', down: 'down' } as const;

export type ObjectivePanelProps = {
  /** Blows a wired bridge. Wired in app/. */
  onBlow: (bridge: number) => void;
};

/** In the assault, top left: the objective and its clock; each bridge with work on it, its
 * wiring, and a Blow button once it's wired. */
export function ObjectivePanel({ onBlow }: ObjectivePanelProps) {
  const objective = useViewModel((vm) => vm.objective);
  const phase = useViewModel((vm) => vm.mission?.phase);
  if (!objective || phase !== 'assault') return null;
  const clock = objective.secondsLeft === undefined ? '' : ` · ${countdownText(objective.secondsLeft)} left`;
  return (
    <div className="objective-panel" data-testid="objective-panel">
      <div className="objective-line">{`${objective.text}${clock}`}</div>
      {objective.charges.map((c) => (
        <div key={c.bridge} className={`charge ${c.state}`} data-testid="charge" data-state={c.state}>
          <span>{c.name}</span>
          <span className="charge-state">
            {c.state === 'wiring' ? `wiring ${Math.round(c.progress * 100)}%` : STATE_TEXT[c.state]}
          </span>
          {c.state === 'wired' && (
            <button type="button" onClick={() => onBlow(c.bridge)}>
              Blow
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
