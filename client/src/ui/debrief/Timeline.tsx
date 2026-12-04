import { useEffect, useRef, useState } from 'react';
import type { TimelineMark } from '../../state/store';
import { labelLeft, layoutTimeline } from './timelineLayout';

/** A row of labels, px. */
const ROW_PX = 30;
const PAD_PX = 16;

/** The battle as a line: the start, each wave, each break (red), each massing report
 * (grey) and the end, with labels laid out so they don't collide. */
export function Timeline({ marks, length }: { marks: readonly TimelineMark[]; length: number }) {
  const track = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(1000);
  useEffect(() => {
    const element = track.current;
    if (!element || typeof ResizeObserver === 'undefined') return undefined;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setWidth(Math.max(100, entry.contentRect.width - 2 * PAD_PX));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const placed = layoutTimeline(marks, length, width);
  const rows = Math.max(1, ...placed.map((p) => p.row + 1));
  return (
    <section className="timeline" aria-label="Timeline" data-testid="timeline" data-tutorial="timeline">
      <b>Timeline</b>
      <div className="timeline-track" ref={track} style={{ height: 22 + rows * ROW_PX }}>
        <div className="timeline-rule" />
        {placed.map((m, i) => (
          <span key={i} className={`timeline-dot dot-${m.kind}`} style={{ left: PAD_PX + m.x }} title={`${m.time} ${m.label}`} />
        ))}
        {placed.map((m, i) => (
          <span key={`l${i}`} className={`timeline-label label-${m.kind}`} style={{ left: PAD_PX + labelLeft(m, width), width: m.width, top: 22 + m.row * ROW_PX }}>
            <span className="muted tabular">{m.time}</span>
            <b>{m.label}</b>
          </span>
        ))}
      </div>
    </section>
  );
}
