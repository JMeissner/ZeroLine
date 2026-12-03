// Lays out the tracing images: press on one to pick it, drag to move it, drag a corner of
// the picked one to scale it (its aspect kept, the opposite corner still). In the two-point
// step (Inspector › Scale by two points) two clicks mark a known length on the image, and
// the editor asks for its true distance. Other tools never touch templates.
import type { Point } from '../doc/doc';
import type { ToolChoice } from '../doc/store';
import { contains, corners, moved, scaledAbout, type Template } from '../doc/templates';
import { distance } from './geometry';
import { type EditorContext, type EditorTool, type Effect, reach, type Sketch, TO_SELECT } from './Tool';

type TemplateChoice = Extract<ToolChoice, { kind: 'template' }>;

type Gesture =
  | { kind: 'idle' }
  | { kind: 'move'; id: string; from: Point; base: Template }
  | { kind: 'scale'; id: string; pivot: Point; corner: Point; base: Template };

export class TemplateTool implements EditorTool {
  private gesture: Gesture = { kind: 'idle' };
  /** The first point of the two-point step. */
  private first: Point | undefined;
  private pointer: Point | undefined;

  constructor(readonly choice: TemplateChoice) {}

  get hint(): string {
    return this.choice.step === 'twoPoints'
      ? 'Click two points a known distance apart on the image · Esc to stop'
      : 'Drag an image to move it · drag a corner to scale it · Add image… in Layers';
  }

  down(at: Point, context: EditorContext): Effect[] {
    const { list, selected } = context.templates;
    if (this.choice.step === 'twoPoints') return this.mark(at, context);
    const picked = list.find((t) => t.id === selected);
    const aspect = (t: Template) => context.templates.aspects[t.file] ?? 1;
    if (picked && picked.shown && !picked.locked) {
      const cs = corners(picked, aspect(picked));
      const i = cs.findIndex((c) => distance(c, at) <= reach(context));
      const corner = cs[i];
      const pivot = cs[(i + 2) % 4];
      if (corner && pivot) {
        this.gesture = { kind: 'scale', id: picked.id, pivot, corner, base: picked };
        return [];
      }
    }
    // The topmost shown, unlocked template under the pointer.
    const hit = [...list].reverse().find((t) => t.shown && !t.locked && contains(t, aspect(t), at));
    if (!hit) {
      this.gesture = { kind: 'idle' };
      return selected === undefined ? [] : [this.templates(context, list, undefined, 'Template', false)];
    }
    this.gesture = { kind: 'move', id: hit.id, from: at, base: hit };
    return hit.id === selected ? [] : [this.templates(context, list, hit.id, 'Template', false)];
  }

  move(at: Point, context: EditorContext): Effect[] {
    this.pointer = at;
    const g = this.gesture;
    if (g.kind === 'move') {
      const next = moved(g.base, [at[0] - g.from[0], at[1] - g.from[1]]);
      return [this.replace(context, next, 'Move template', false)];
    }
    if (g.kind === 'scale') {
      // The pointer projected onto the corner's diagonal: the share of it kept.
      const d: Point = [g.corner[0] - g.pivot[0], g.corner[1] - g.pivot[1]];
      const length = d[0] * d[0] + d[1] * d[1];
      if (length === 0) return [];
      const factor = ((at[0] - g.pivot[0]) * d[0] + (at[1] - g.pivot[1]) * d[1]) / length;
      if (!(factor > 0)) return [];
      return [this.replace(context, scaledAbout(g.base, factor, g.pivot), 'Scale template', false)];
    }
    return [];
  }

  up(_at: Point, context: EditorContext): Effect[] {
    const g = this.gesture;
    this.gesture = { kind: 'idle' };
    if (g.kind === 'idle') return [];
    const now = context.templates.list.find((t) => t.id === g.id);
    // The gesture's end is saved; its moves weren't.
    return now ? [this.replace(context, now, g.kind === 'move' ? 'Moved template' : 'Scaled template', true)] : [];
  }

  key(key: string): Effect[] {
    if (key !== 'Escape') return [];
    this.first = undefined;
    return this.choice.step === 'twoPoints' ? [{ kind: 'tool', tool: { kind: 'template', step: 'arrange' } }] : [TO_SELECT];
  }

  sketches(context: EditorContext): Sketch[] {
    const out: Sketch[] = [];
    const picked = context.templates.list.find((t) => t.id === context.templates.selected);
    if (picked && picked.shown) {
      out.push({ kind: 'template', corners: corners(picked, context.templates.aspects[picked.file] ?? 1), handles: !picked.locked });
    }
    if (this.first) out.push({ kind: 'measure', from: this.first, to: this.pointer ?? this.first, rings: [] });
    return out;
  }

  /** The two-point step: the first click marks a point, the second asks for the distance. */
  private mark(at: Point, context: EditorContext): Effect[] {
    const picked = context.templates.selected;
    if (picked === undefined) return [{ kind: 'status', text: 'Pick a template first' }];
    if (!this.first) {
      this.first = at;
      return [{ kind: 'status', text: 'Click the second point' }];
    }
    const a = this.first;
    this.first = undefined;
    return [
      { kind: 'askDistance', template: picked, a, b: at },
      { kind: 'tool', tool: { kind: 'template', step: 'arrange' } },
    ];
  }

  private replace(context: EditorContext, next: Template, label: string, save: boolean): Effect {
    const list = context.templates.list.map((t) => (t.id === next.id ? next : t));
    return this.templates(context, list, next.id, label, save);
  }

  private templates(context: EditorContext, list: readonly Template[], selected: string | undefined, label: string, save: boolean): Effect {
    return { kind: 'templates', templates: { ...context.templates, list, selected }, label, save };
  }
}
