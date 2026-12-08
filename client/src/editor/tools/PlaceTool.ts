// Places one-point features: an entry, a rally or staging point, an air entry, or a label. A click on an
// empty spot adds one; a press on one of its kind picks it, and dragging moves it.
import type { Label, MapPoint } from '../../bridge/mapSource';
import type { FeatureKey, Point } from '../doc/doc';
import { addFeature, moveFeatures, nextId, snapVertex, uniqueName } from '../doc/edits';
import type { ToolChoice } from '../doc/store';
import { pick } from './features';
import { type EditorContext, type EditorTool, type Effect, edit, type Sketch, TO_SELECT } from './Tool';

type PlaceChoice = Extract<ToolChoice, { kind: 'point' | 'label' }>;

const NAME: Record<MapPoint['kind'], string> = { entry: 'Entry', rally: 'Rally', staging: 'Staging', airEntry: 'Air entry' };

let drags = 0;

export class PlaceTool implements EditorTool {
  private drag: { key: FeatureKey; from: Point; group: string } | undefined;

  constructor(readonly choice: PlaceChoice) {}

  get hint(): string {
    return this.choice.kind === 'label' ? 'Click to place a label · drag one to move it' : `Click to place a ${this.choice.pointKind} point · drag one to move it`;
  }

  down(at: Point, context: EditorContext): Effect[] {
    const list = this.choice.kind === 'label' ? 'labels' : 'points';
    const hit = pick(context.doc, at, context, [list]);
    if (hit) {
      this.drag = { key: hit, from: at, group: `place-${++drags}` };
      return [{ kind: 'select', selection: [hit] }];
    }
    const doc = context.doc;
    const p = snapVertex(at);
    if (this.choice.kind === 'label') {
      const id = nextId(doc, 'labels');
      const label: Label = { id, kind: 'place', text: 'Label', at: p };
      return [edit(addFeature(doc, 'labels', label), 'New label'), { kind: 'select', selection: [{ list: 'labels', id }] }];
    }
    const kind = this.choice.pointKind;
    const id = nextId(doc, 'points');
    const point: MapPoint = { id, kind, name: uniqueName(doc, 'points', NAME[kind]), at: p };
    return [edit(addFeature(doc, 'points', point), `New ${kind} point`), { kind: 'select', selection: [{ list: 'points', id }] }];
  }

  move(at: Point, context: EditorContext): Effect[] {
    const d = this.drag;
    if (!d) return [];
    const by = snapVertex([at[0] - d.from[0], at[1] - d.from[1]]);
    if (by[0] === 0 && by[1] === 0) return [];
    d.from = [d.from[0] + by[0], d.from[1] + by[1]];
    return [edit(moveFeatures(context.doc, [d.key], by), 'Move', d.group)];
  }

  up(): Effect[] {
    this.drag = undefined;
    return [];
  }

  key(key: string): Effect[] {
    return key === 'Escape' && !this.drag ? [TO_SELECT] : [];
  }

  sketches(): Sketch[] {
    return [];
  }
}
