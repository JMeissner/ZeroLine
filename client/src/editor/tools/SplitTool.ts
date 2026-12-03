// Splits a sector: click the points of a cut from one of its edges across to another, and
// double-click or press Enter. Esc cancels, Backspace takes the last point back.
import type { Point } from '../doc/doc';
import type { ToolChoice } from '../doc/store';
import { snapped } from './features';
import { splitSector } from './sectors';
import { type EditorContext, type EditorTool, type Effect, edit, type Modifiers, type Sketch, TO_SELECT } from './Tool';

export class SplitTool implements EditorTool {
  readonly choice: ToolChoice = { kind: 'split' };
  readonly hint = 'Click a line across a sector, edge to edge · Enter to cut it in two';
  private points: Point[] = [];
  private hover: Point | undefined;

  down(at: Point, context: EditorContext, modifiers: Modifiers): Effect[] {
    if (modifiers.clicks >= 2) return this.finish(context);
    this.points.push(snapped(at, context).at);
    return [];
  }

  move(at: Point, context: EditorContext): Effect[] {
    this.hover = snapped(at, context).at;
    return [];
  }

  up(): Effect[] {
    return [];
  }

  key(key: string, context: EditorContext): Effect[] {
    if (key === 'Escape') {
      if (this.points.length === 0) return [TO_SELECT];
      this.points = [];
    }
    if (key === 'Backspace') this.points.pop();
    if (key === 'Enter') return this.finish(context);
    return [];
  }

  sketches(): Sketch[] {
    const points = this.hover ? [...this.points, this.hover] : this.points;
    if (points.length === 0) return [];
    return [{ kind: 'cut', points }];
  }

  private finish(context: EditorContext): Effect[] {
    const cut = this.points;
    this.points = [];
    if (cut.length < 2) return [{ kind: 'status', text: 'A cut needs 2 points' }];
    const prefer = context.selection.find((k) => k.list === 'sectors')?.id;
    const split = splitSector(context.doc, cut, context.flatten, prefer);
    if (typeof split === 'string') return [{ kind: 'status', text: split }];
    return [edit(split.doc, 'Split sector'), { kind: 'select', selection: split.keys }];
  }
}
