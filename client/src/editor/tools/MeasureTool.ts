// Measures: drag from one point to another for the distance in meters, with rings at the
// ranges of the weapons in content/ around the start. Changes nothing.
import type { Point } from '../doc/doc';
import type { ToolChoice } from '../doc/store';
import { snapped } from './features';
import { distance } from './geometry';
import { type EditorContext, type EditorTool, type Effect, type Sketch, TO_SELECT } from './Tool';

export class MeasureTool implements EditorTool {
  readonly choice: ToolChoice = { kind: 'measure' };
  readonly hint = 'Drag from one point to another · the rings are the weapons’ ranges';
  private from: Point | undefined;
  private to: Point | undefined;
  private held = false;

  down(at: Point, context: EditorContext): Effect[] {
    this.from = snapped(at, context).at;
    this.to = this.from;
    this.held = true;
    return [];
  }

  move(at: Point, context: EditorContext): Effect[] {
    if (!this.held || !this.from) return [];
    this.to = snapped(at, context).at;
    return [{ kind: 'status', text: `${Math.round(distance(this.from, this.to) * 10) / 10} m` }];
  }

  up(): Effect[] {
    this.held = false;
    return [];
  }

  key(key: string): Effect[] {
    if (key !== 'Escape') return [];
    if (!this.from) return [TO_SELECT];
    this.from = this.to = undefined;
    return [];
  }

  sketches(context: EditorContext): Sketch[] {
    if (!this.from || !this.to) return [];
    return [{ kind: 'measure', from: this.from, to: this.to, rings: context.ranges }];
  }
}
