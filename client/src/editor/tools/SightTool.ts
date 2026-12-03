// Sight: press and hold on a point to shade what an eye there sees out to the chosen range
// (a unit's sight or a weapon's reach), with the simulation's own shadowcasting on the latest
// build. Drag to move the eye. Changes nothing.
import type { Point } from '../doc/doc';
import type { ToolChoice } from '../doc/store';
import { type EditorContext, type EditorTool, type Effect, type Sketch, TO_SELECT } from './Tool';

type SightChoice = Extract<ToolChoice, { kind: 'sight' }>;

export class SightTool implements EditorTool {
  private eye: Point | undefined;
  private held = false;

  readonly hint = 'Hold on a point to see what an eye there sees · pick the range beside the tool';

  constructor(readonly choice: SightChoice) {}

  down(at: Point, context: EditorContext): Effect[] {
    this.eye = at;
    this.held = true;
    return context.sightFrom ? [] : [{ kind: 'status', text: 'Sight needs a map that builds' }];
  }

  move(at: Point): Effect[] {
    if (this.held) this.eye = at;
    return [];
  }

  up(): Effect[] {
    this.held = false;
    return [];
  }

  key(key: string): Effect[] {
    if (key !== 'Escape') return [];
    if (!this.eye) return [TO_SELECT];
    this.eye = undefined;
    return [];
  }

  sketches(context: EditorContext): Sketch[] {
    if (!this.eye || !context.sightFrom) return [];
    const seen = context.sightFrom(this.eye, this.choice.range);
    return [{ kind: 'sight', eye: this.eye, range: this.choice.range, cell: seen.cell, cells: seen.cells }];
  }
}
