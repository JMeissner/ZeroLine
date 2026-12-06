import { type CellArea, type Command, PLAYER, type Vec2 } from '../bridge/protocol';
import { everyCell, footprintAt, isDrag } from './geometry';
import { lineAlong, structureCost, structureSize } from './structures';
import { NO_PREVIEW, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** What a release would build: where, turned or not, and a dragged line's length. */
type Plan = { area: CellArea; turned: boolean; length: number | undefined; cost: number };

/** Prep: buys a structure. Its footprint follows the pointer, snapped to cells; R turns it
 * 90°; a click places it. Sandbags and roadblocks are lines: a drag lays one as long as
 * the drag (within its bounds and the budget), paid per cell. */
export class BuildTool implements Tool {
  readonly kind = 'build';
  private turned = false;
  private hover: Vec2 | undefined;
  private press: Vec2 | undefined;
  private plan: Plan | undefined;
  private shape: Shape | undefined;

  constructor(readonly structure: number) {}

  isTurned(): boolean {
    return this.turned;
  }

  /** The line being dragged, if any: how long (cells) and what it costs. */
  line(): { cells: number; cost: number } | undefined {
    return this.press && this.plan?.length !== undefined ? { cells: this.plan.length, cost: this.plan.cost } : undefined;
  }

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    this.press = at;
    this.hover = at;
    this.refresh(context);
    return [];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    this.hover = at;
    this.refresh(context);
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    if (!this.press) return [];
    this.hover = at;
    this.refresh(context);
    const plan = this.plan;
    this.press = undefined;
    this.refresh(context);
    if (!plan) return [];
    const order = {
      kind: 'build',
      structure: this.structure,
      at: { x: plan.area.x, y: plan.area.y },
      turned: plan.turned,
      ...(plan.length === undefined ? {} : { length: plan.length }),
    } as const;
    return [{ player: PLAYER, order }];
  }

  onKey(key: string, context: ToolContext): Command[] {
    if (key === 'r' || key === 'R') {
      this.turned = !this.turned;
      this.refresh(context);
    } else if (key === 'Escape') {
      this.press = undefined;
      this.refresh(context);
    }
    return [];
  }

  update(context: ToolContext): void {
    this.refresh(context);
  }

  preview(): ToolPreview {
    return { ...NO_PREVIEW, shape: this.shape };
  }

  /** A drag lays a line; otherwise (a click, a hover, a fixed shape) the footprint under the
   * pointer, as turned. */
  private planAt(context: ToolContext): Plan | undefined {
    const def = context.catalog.structures[this.structure];
    if (!def || !this.hover) return undefined;
    const line = this.press && isDrag(this.press, this.hover, context.cellSize) ? lineAlong(def, this.press, this.hover, context.cellSize, context.budget) : undefined;
    if (line) return { ...line, cost: structureCost(def, line.area) };
    const { width, height } = structureSize(def, this.turned);
    const area = footprintAt(this.press ?? this.hover, width, height, context.cellSize);
    return { area, turned: this.turned, length: undefined, cost: structureCost(def, area) };
  }

  private refresh(context: ToolContext): void {
    this.plan = this.planAt(context);
    if (!this.plan) {
      this.shape = undefined;
      return;
    }
    const ok = this.plan.cost <= context.budget && everyCell(this.plan.area, context.deployable);
    this.shape = { kind: 'footprint', area: this.plan.area, hint: ok ? 'ok' : 'blocked' };
  }
}
