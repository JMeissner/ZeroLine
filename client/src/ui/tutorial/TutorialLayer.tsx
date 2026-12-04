import { useEffect, useState } from 'react';
import { type ScreenRect, type TutorialCard, useViewModel } from '../../state/store';
import { Button } from '../kit/Button';
import { cardPlace } from './place';

export type TutorialLayerProps = {
  onNext: () => void;
  onLeave: () => void;
};

/** The window's size, kept up to date. */
function useScreen(): { width: number; height: number } {
  const [size, setSize] = useState({ width: window.innerWidth, height: window.innerHeight });
  useEffect(() => {
    const resize = () => setSize({ width: window.innerWidth, height: window.innerHeight });
    window.addEventListener('resize', resize);
    return () => window.removeEventListener('resize', resize);
  }, []);
  return size;
}

/** The dim as one path: the screen, less each hole (even-odd). */
export function dimPath(holes: readonly ScreenRect[], screen: { width: number; height: number }): string {
  const rect = (r: ScreenRect) => `M${r.x},${r.y}h${r.width}v${r.height}h${-r.width}Z`;
  return [rect({ x: 0, y: 0, width: screen.width, height: screen.height }), ...holes.map(rect)].join('');
}

function Card({ card, at, onNext, onLeave }: { card: TutorialCard; at: { x: number; y: number } } & TutorialLayerProps) {
  return (
    <section
      className="panel tutorial-card"
      aria-label="Tutorial"
      aria-live="polite"
      style={{ left: at.x, top: at.y }}
      data-testid="tutorial-card"
    >
      <span className="tutorial-count muted tabular">
        Tutorial · {card.n} of {card.of}
      </span>
      <p className="tutorial-text">{card.text}</p>
      {card.problem && (
        <p className="tutorial-problem" data-testid="tutorial-problem">
          {card.problem}
        </p>
      )}
      <div className="tutorial-actions">
        <Button variant="quiet" onClick={onLeave}>
          Leave tutorial
        </Button>
        {card.act === 'read' && (
          <Button variant="primary" keyHint="Enter" onClick={onNext}>
            Next
          </Button>
        )}
      </div>
    </section>
  );
}

/**
 * The tutorial over the battle or the debrief (plan M12, Decision 9): the screen dimmed but
 * for the holes over what the card points at, each outlined, and the card beside them, with
 * Next (a card to read) and Leave tutorial. The clicks a locked card refuses are refused in
 * `app/` (the dim only shows it). While the battle fast-forwards: a small tag. Carries
 * `data-tutorial-step`, `-act`, `-lock` and `-holes` for the e2e test.
 */
export function TutorialLayer({ onNext, onLeave }: TutorialLayerProps) {
  const tutorial = useViewModel((vm) => vm.tutorial);
  const screen = useScreen();
  if (tutorial.kind === 'off') return null;
  if (tutorial.kind === 'running') {
    return tutorial.pace === 'fast' ? (
      <div className="tutorial-layer" data-tutorial-running="fast">
        <span className="tutorial-fast">Fast-forward</span>
      </div>
    ) : (
      <div className="tutorial-layer" data-tutorial-running="normal" />
    );
  }
  const { card, holes } = tutorial;
  return (
    <div
      className="tutorial-layer"
      data-tutorial-step={card.id}
      data-tutorial-act={card.act}
      data-tutorial-lock={card.lock}
      data-tutorial-holes={JSON.stringify(holes)}
      data-testid="tutorial"
    >
      <svg className="tutorial-dim" width={screen.width} height={screen.height} aria-hidden="true">
        <path d={dimPath(holes, screen)} fillRule="evenodd" />
      </svg>
      {holes.map((h, i) => (
        <span key={i} className="tutorial-hole" style={{ left: h.x, top: h.y, width: h.width, height: h.height }} />
      ))}
      <Card card={card} at={cardPlace(holes, screen)} onNext={onNext} onLeave={onLeave} />
    </div>
  );
}
