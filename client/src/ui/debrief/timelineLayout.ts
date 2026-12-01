// Where the timeline's labels go so they don't collide (plan M11.1, Decision 15): each mark
// at its time along the track; its label in the first row where it doesn't overlap the
// label before it. Pure.
import type { TimelineMark } from '../../state/store';

/** A label's width estimate: its text at about this many px per character, plus padding. */
const CHAR_PX = 6.4;
const PAD_PX = 10;

export type PlacedMark = TimelineMark & {
  /** Center, px from the track's start. */
  x: number;
  /** 0, 1, … */
  row: number;
  /** The label's estimated width, px. */
  width: number;
};

export function labelWidth(mark: TimelineMark): number {
  return Math.max(mark.label.length, mark.time.length) * CHAR_PX + PAD_PX;
}

/** Places `marks` on a track `width` px wide covering `0…length` s. */
export function layoutTimeline(marks: readonly TimelineMark[], length: number, width: number): PlacedMark[] {
  const span = Math.max(1, length);
  /** Per row, where its last label ends. */
  const ends: number[] = [];
  return [...marks]
    .sort((a, b) => a.at - b.at)
    .map((mark) => {
      const w = labelWidth(mark);
      const x = Math.min(width, Math.max(0, (mark.at / span) * width));
      const left = Math.min(Math.max(0, x - w / 2), Math.max(0, width - w));
      let row = ends.findIndex((end) => end <= left);
      if (row < 0) row = ends.length;
      ends[row] = left + w;
      return { ...mark, x, row, width: w };
    });
}

/** The left edge of a placed label (clamped inside the track). */
export function labelLeft(mark: PlacedMark, width: number): number {
  return Math.min(Math.max(0, mark.x - mark.width / 2), Math.max(0, width - mark.width));
}
