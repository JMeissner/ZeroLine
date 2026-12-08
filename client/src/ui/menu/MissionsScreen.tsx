import { KEYS } from '../../state/keys';
import { type BestMedals, type MissionCard, type MissionId, useViewModel } from '../../state/store';
import { count } from '../format';
import { MapView } from '../hud/MapView';
import { Button } from '../kit/Button';
import { Crumbs } from '../kit/Crumbs';
import { MedalRow, TIER_NAMES, TIERS } from '../kit/Medal';

export type MissionsScreenProps = {
  onBack: () => void;
  onPlay: (mission: MissionId) => void;
  /** Shows a mission's details (a click on its row). */
  onHighlight: (mission: MissionId) => void;
};

/** `3 of 10 medals`: the tiers reached, of every tier of every mission. */
export function medalsText(missions: readonly MissionCard[], best: BestMedals): string {
  const earned = missions.reduce((n, m) => {
    const tier = best[m.id];
    return n + (tier === undefined ? 0 : TIERS.indexOf(tier) + 1);
  }, 0);
  return `${earned} of ${missions.length * TIERS.length} medals`;
}

/** A mission's map with its starting ground and the sectors to keep. */
function CardMap({ card }: { card: MissionCard }) {
  if (!card.picture) return null;
  return (
    <MapView
      picture={card.picture}
      washes={card.territory.map((h) => (h === 'attacker' ? 'enemy' : 'none'))}
      keep={card.keep}
      label={`${card.map}: the starting ground and the sectors to keep`}
    />
  );
}

/** A row of the list: the map small, the name, map and length, the question, the best
 * medal; a click shows its details, Play plays it. */
function Row({ card, highlighted, onPlay, onHighlight }: { card: MissionCard; highlighted: boolean; onPlay: () => void; onHighlight: () => void }) {
  const best = useViewModel((vm) => vm.best[card.id]);
  return (
    <article className={highlighted ? 'mission-card highlighted' : 'mission-card'} data-testid="mission-card" data-mission={card.id}>
      <button type="button" className="mission-pick" aria-pressed={highlighted} onClick={onHighlight}>
        <span className="mission-thumb">
          <CardMap card={card} />
        </span>
        <span className="mission-text">
          <b className="mission-name">{card.name}</b>
          <span className="muted">
            {card.map} · {card.length}
          </span>
          <span className="mission-question">{card.question}</span>
        </span>
      </button>
      <span className="mission-side">
        <span className="card-best">
          <MedalRow best={best} />
          <span className="muted">{best ? `Best: ${TIER_NAMES[best]}` : 'Not played'}</span>
        </span>
        <Button className="play" onClick={onPlay} aria-label={`Play ${card.name}`}>
          Play
        </Button>
      </span>
    </article>
  );
}

/** The highlighted mission: its map large, the brief, the objective and the facts, the
 * medals to reach, and Start mission. */
function Detail({ card, onPlay }: { card: MissionCard; onPlay: () => void }) {
  const best = useViewModel((vm) => vm.best[card.id]);
  const support = card.abilities.length > 0 ? card.abilities.join(', ') : undefined;
  return (
    <main className="mission-detail panel" aria-label={card.name}>
      <div className="detail-map">
        <CardMap card={card} />
        <span className="detail-title panel">
          <span className="muted">
            Mission {card.n} · {card.map} · {card.area}
          </span>
          <h2>{card.name}</h2>
        </span>
      </div>
      <div className="detail-body">
        <div className="detail-brief">
          <span className="divider">Briefing</span>
          <p className="question">{card.question}</p>
          <p className="brief">{card.brief}</p>
        </div>
        <dl className="detail-facts">
          <dt>Objective</dt>
          <dd className="objective-line">{card.objective}</dd>
          <dt>Enemy</dt>
          <dd>{card.enemy}</dd>
          <dt>Length</dt>
          <dd>{card.length}</dd>
          <dt>Budget</dt>
          <dd>{count(card.budget)}</dd>
          {support && (
            <>
              <dt>Support</dt>
              <dd>{support}</dd>
            </>
          )}
        </dl>
      </div>
      <div className="detail-foot">
        <span className="card-best">
          <MedalRow best={best} />
          <span className="muted">{best ? `Your best: ${TIER_NAMES[best]}` : 'Not played yet'}</span>
        </span>
        <Button variant="primary" className="btn-chevron" keyHint={KEYS.play} onClick={onPlay}>
          Start mission
        </Button>
      </div>
    </main>
  );
}

/** The mission list: a row per mission on the left (and the maps made in the editor under
 * them), the highlighted one's map and details on the right. ← → (or ↑ ↓) move the
 * highlight, Enter plays it. */
export function MissionsScreen({ onBack, onPlay, onHighlight }: MissionsScreenProps) {
  const missions = useViewModel((vm) => vm.missions);
  const best = useViewModel((vm) => vm.best);
  const highlight = useViewModel((vm) => vm.highlight ?? vm.missions[0]?.id);
  const current = missions.find((m) => m.id === highlight);
  return (
    <div className="page missions-screen" data-testid="missions">
      <header className="top-bar page-bar">
        <Crumbs step="Missions" />
        <div className="top-right">
          <span className="muted">{medalsText(missions, best)}</span>
          <Button keyHint={KEYS.back} onClick={onBack}>
            ‹ Back
          </Button>
        </div>
      </header>
      <aside className="mission-list panel" aria-label="Missions">
        <span className="divider">Missions</span>
        {missions.map((card) => (
          <Row key={card.id} card={card} highlighted={card.id === highlight} onPlay={() => onPlay(card.id)} onHighlight={() => onHighlight(card.id)} />
        ))}
        <YourMaps onPlay={onPlay} />
      </aside>
      {current && <Detail card={current} onPlay={() => onPlay(current.id)} />}
    </div>
  );
}

/** The maps made in the editor, each with its missions. */
function YourMaps({ onPlay }: { onPlay: (mission: MissionId) => void }) {
  const maps = useViewModel((vm) => vm.yourMaps);
  const best = useViewModel((vm) => vm.best);
  if (maps.length === 0) return null;
  return (
    <section className="your-maps" aria-label="Your maps" data-testid="your-maps">
      <span className="divider">Your maps</span>
      {maps.map((m) => (
        <div key={m.map} className="your-map">
          <div className="your-map-head">
            {m.picture && <img src={m.picture} alt="" />}
            <h3>{m.title}</h3>
          </div>
          <ul>
            {m.missions.map((mission) => {
              const tier = best[mission.id];
              return (
                <li key={mission.id} className="your-mission" data-mission={mission.id}>
                  <div>
                    <strong>{mission.name}</strong>
                    <p className="objective-line">{mission.objective}</p>
                  </div>
                  <span className="card-best">
                    <MedalRow best={tier} />
                  </span>
                  <Button className="play" onClick={() => onPlay(mission.id)} aria-label={`Play ${mission.name}`}>
                    Play
                  </Button>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </section>
  );
}
