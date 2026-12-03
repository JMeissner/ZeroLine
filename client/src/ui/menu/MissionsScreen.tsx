import { KEYS } from '../../state/keys';
import { type BestMedals, type MissionCard, type MissionId, useViewModel } from '../../state/store';
import { count } from '../format';
import { Button } from '../kit/Button';
import { MedalRow, TIER_NAMES, TIERS } from '../kit/Medal';
import { MapView } from '../hud/MapView';

export type MissionsScreenProps = {
  onBack: () => void;
  onPlay: (mission: MissionId) => void;
};

/** `3 of 10 medals`: the tiers reached, of every tier of every mission. */
export function medalsText(missions: readonly MissionCard[], best: BestMedals): string {
  const earned = missions.reduce((n, m) => {
    const tier = best[m.id];
    return n + (tier === undefined ? 0 : TIERS.indexOf(tier) + 1);
  }, 0);
  return `${earned} of ${missions.length * TIERS.length} medals`;
}

function Card({ card, highlighted, onPlay }: { card: MissionCard; highlighted: boolean; onPlay: () => void }) {
  const picture = useViewModel((vm) => vm.picture);
  const best = useViewModel((vm) => vm.best[card.id]);
  const support = card.abilities.length > 0 ? ` · ${card.abilities.join(', ')}` : '';
  return (
    <article className={highlighted ? 'mission-card highlighted' : 'mission-card'} data-testid="mission-card" data-mission={card.id}>
      <div className="card-map">
        {picture && (
          <MapView
            picture={picture}
            washes={card.territory.map((h) => (h === 'attacker' ? 'enemy' : 'none'))}
            keep={card.keep}
            label={`${card.map}: the starting ground and the sectors to keep`}
          />
        )}
        <span className="card-area">{card.area}</span>
      </div>
      <div className="card-body">
        <div className="card-head">
          <span className="muted">
            Mission {card.n} · {card.map}
          </span>
          <h2>{card.name}</h2>
          <p className="question">{card.question}</p>
        </div>
        <p className="objective-line">{card.objective}</p>
        <p className="brief">{card.brief}</p>
        <dl>
          <dt>Length</dt>
          <dd>{card.length}</dd>
          <dt>Budget</dt>
          <dd>
            {count(card.budget)}
            {support}
          </dd>
          <dt>Enemy</dt>
          <dd>{card.enemy}</dd>
        </dl>
        <div className="card-foot">
          <span className="card-best">
            <MedalRow best={best} />
            <span className="muted">{best ? `Best: ${TIER_NAMES[best]}` : 'Not played'}</span>
          </span>
          <Button variant={highlighted ? 'primary' : 'secondary'} className="play" keyHint={highlighted ? KEYS.play : undefined} onClick={onPlay} aria-label={`Play ${card.name}`}>
            Play
          </Button>
        </div>
      </div>
    </article>
  );
}

/** The mission list: one card per mission with its map, objective, brief, length, budget,
 * enemy and best medal. ← → move the highlight, Enter plays it. */
export function MissionsScreen({ onBack, onPlay }: MissionsScreenProps) {
  const missions = useViewModel((vm) => vm.missions);
  const best = useViewModel((vm) => vm.best);
  const highlight = useViewModel((vm) => vm.highlight ?? vm.missions[0]?.id);
  return (
    <div className="page missions-screen" data-testid="missions">
      <header className="page-head">
        <Button keyHint={KEYS.back} onClick={onBack}>
          ‹ Back
        </Button>
        <h1>Missions</h1>
        <span className="muted page-head-right">{medalsText(missions, best)}</span>
      </header>
      <div className="cards">
        {missions.map((card) => (
          <Card key={card.id} card={card} highlighted={card.id === highlight} onPlay={() => onPlay(card.id)} />
        ))}
      </div>
      <YourMaps onPlay={onPlay} />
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
      <h2>Your maps</h2>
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
                    <p className="brief">{mission.brief}</p>
                  </div>
                  <span className="card-best">
                    <MedalRow best={tier} />
                  </span>
                  <Button variant="secondary" className="play" onClick={() => onPlay(mission.id)} aria-label={`Play ${mission.name}`}>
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
