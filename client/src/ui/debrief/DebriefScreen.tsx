import { useEffect, useRef } from 'react';
import type { Tier } from '../../bridge/protocol';
import { KEYS } from '../../state/keys';
import { type DebriefView, useViewModel, type WorldRect } from '../../state/store';
import { count, countdownText } from '../format';
import { Button } from '../kit/Button';
import { Crumbs } from '../kit/Crumbs';
import { Medal, TIER_NAMES, TIERS } from '../kit/Medal';
import { Meter } from '../kit/Meter';
import { MomentumChart } from './MomentumChart';
import { Timeline } from './Timeline';

export type DebriefScreenProps = {
  onTryAgain: () => void;
  onChangeDefense: () => void;
  onMissions: () => void;
  /** After the tutorial: the mission it leads to. */
  onPlayNext: () => void;
  /** The field's frame on the screen (px), to fit the map into; none when it goes. */
  onFrame: (rect: WorldRect | undefined) => void;
};

/** The hole the battlefield shows through: its rect goes to `onFrame` whenever it moves. */
function Field({ onFrame }: { onFrame: DebriefScreenProps['onFrame'] }) {
  const frame = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = frame.current;
    if (!element) return undefined;
    const report = () => {
      const r = element.getBoundingClientRect();
      onFrame({ x: r.left, y: r.top, width: r.width, height: r.height });
    };
    report();
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(report);
    observer?.observe(element);
    window.addEventListener('resize', report);
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', report);
      onFrame(undefined);
    };
  }, [onFrame]);
  return <div className="debrief-field" ref={frame} data-testid="debrief-field" />;
}

function WhatBroke({ d }: { d: DebriefView }) {
  if (d.breaks.length === 0) return null;
  return (
    <section className="what-broke" aria-label="What broke">
      <h2>What broke</h2>
      <ol>
        {d.breaks.map((b) => (
          <li key={b.n} className="break">
            <span className="break-n">{b.n}</span>
            <b>{b.sector}</b>
            <span className="muted tabular">{b.at}</span>
            <span className="break-why muted">{b.why.join(' · ')}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

function ScoreCard({ d }: { d: DebriefView }) {
  if (!d.card) return null;
  return (
    <section className="score" aria-label="Score">
      <h2>Score</h2>
      <table className="score-card" data-testid="score-card">
        <tbody>
          {d.card.map((t) => (
            <tr key={t.label}>
              <td>{t.label}</td>
              <td className="points tabular">{count(t.points)}</td>
            </tr>
          ))}
          <tr className="total">
            <td>Score</td>
            <td className="points tabular">{count(d.total ?? 0)}</td>
          </tr>
        </tbody>
      </table>
    </section>
  );
}

function Medals({ tier, best }: { tier: Tier | undefined; best: Tier | undefined }) {
  return (
    <div className="debrief-medals" data-tutorial="medal">
      <div className="medals-head">
        <b data-testid="medal">{tier ? TIER_NAMES[tier] : 'No medal this time'}</b>
        <span className="muted">{best ? `Best: ${TIER_NAMES[best]}` : 'Best: none yet'}</span>
      </div>
      <div className="medal-tiles">
        {TIERS.map((t) => (
          <span key={t} className={t === tier ? 'medal-tile earned' : 'medal-tile'}>
            <Medal tier={t} state={t === tier ? 'earned' : 'empty'} size="small" />
            {TIER_NAMES[t]}
          </span>
        ))}
      </div>
    </div>
  );
}

/** The debrief's buttons: Try again and Change the defense, or after the tutorial the
 * mission it leads to (plan M12, Decision 10); and Missions. */
function Actions({ onTryAgain, onChangeDefense, onMissions, onPlayNext }: Omit<DebriefScreenProps, 'onFrame'>) {
  const tutorial = useViewModel((vm) => vm.screen.kind === 'debrief' && vm.screen.mode === 'tutorial');
  const next = useViewModel((vm) => vm.tutorialNext);
  return (
    <div className="debrief-actions">
      {tutorial ? (
        <Button variant="primary" className="btn-chevron" keyHint={KEYS.playNext} onClick={onPlayNext} data-tutorial="next">
          Play {next?.name ?? 'the next mission'}
        </Button>
      ) : (
        <>
          <Button variant="primary" className="btn-chevron" keyHint={KEYS.tryAgain} onClick={onTryAgain}>
            Try again
          </Button>
          <Button keyHint={KEYS.changeDefense} onClick={onChangeDefense}>
            Change the defense
          </Button>
        </>
      )}
      <Button keyHint={KEYS.debriefMissions} onClick={onMissions}>
        Missions
      </Button>
    </div>
  );
}

/** After the battle (plan M11.1, Decision 15): the outcome and how long the line held, the
 * actions, the frozen field in a frame (the canvas shows through it), what broke, a win's
 * score, the momentum, the stats, the medals and the timeline. */
export function DebriefScreen({ onTryAgain, onChangeDefense, onMissions, onPlayNext, onFrame }: DebriefScreenProps) {
  const d = useViewModel((vm) => vm.debrief);
  const best = useViewModel((vm) => (vm.screen.kind === 'debrief' ? vm.best[vm.screen.mission] : undefined));
  if (!d) return null;
  const won = d.outcome === 'won';
  return (
    <div className="debrief-page" data-testid="debrief" data-outcome={d.outcome}>
      <header className="top-bar page-bar">
        <Crumbs step="Debrief" where={d.mission} />
      </header>
      <header className="debrief-head">
        <div className="debrief-title">
          <span className="debrief-tag-line muted">
            <span className={won ? 'outcome-tag won' : 'outcome-tag lost'}>{won ? 'Victory' : 'Defeat'}</span>
            {d.mission}
          </span>
          <h1 data-testid="debrief-title">{d.title}</h1>
          <p className="debrief-sentence">{d.story[0]}</p>
        </div>
        <div className="time-held">
          <div className="time-held-head">
            <b>Time held</b>
            <span className="tabular">
              <b className="big">{countdownText(d.held)}</b>
              <span className="muted"> of {countdownText(d.seconds)}</span>
            </span>
          </div>
          <Meter label="Time held" value={d.seconds > 0 ? d.held / d.seconds : 1} tone="ink" className="time-meter" />
          <div className="time-held-foot muted tabular">
            <span>0:00</span>
            <span className={won ? 'note' : 'note short'}>{d.heldNote}</span>
            <span>{countdownText(d.seconds)}</span>
          </div>
        </div>
        <Actions onTryAgain={onTryAgain} onChangeDefense={onChangeDefense} onMissions={onMissions} onPlayNext={onPlayNext} />
      </header>
      <Field onFrame={onFrame} />
      <aside className="debrief-side">
        <ScoreCard d={d} />
        <WhatBroke d={d} />
        {d.story.length > 1 && (
          <section className="story" aria-label="How it went">
            {d.story.slice(1).map((line) => (
              <p key={line} className="muted">
                {line}
              </p>
            ))}
          </section>
        )}
        {d.enemy.length > 0 && (
          <section className="story" aria-label="How the enemy fought" data-testid="debrief-enemy">
            <h2>How the enemy fought</h2>
            {d.enemy.map((line) => (
              <p key={line} className="muted">
                {line}
              </p>
            ))}
          </section>
        )}
        <MomentumChart samples={d.momentum} length={d.held} breaks={d.breakSeconds} />
        <dl className="stats">
          {d.stats.map((s) => (
            <div key={s.label} className="stat">
              <dt>{s.label}</dt>
              <dd className="tabular">{s.value}</dd>
            </div>
          ))}
        </dl>
        <Medals tier={d.tier} best={best} />
      </aside>
      <Timeline marks={d.timeline} length={d.held} />
    </div>
  );
}
