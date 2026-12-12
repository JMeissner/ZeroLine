import { lineCells } from '../bridge/lines';
import { type Cell, type CellArea, type Command, type Layout, PLAYER, type SquadRef, type Vec2 } from '../bridge/protocol';
import { areaCenter, cellOf, everyCell, footprintAt, isDrag } from './geometry';
import { cheapest, type Line, lineAlong, lineEndNear, structureSize } from './structures';
import { type Modifiers, NO_PREVIEW, type Placing, type Shape, type Tool, type ToolContext, type ToolKind, type ToolPreview } from './Tool';

/** Who builds: the budget in prep (at once), or a squad of engineers in the assault (for free,
 * cell by cell). */
export type Builder = { kind: 'budget' } | { kind: 'engineers'; squad: SquadRef };

/** What a release would build: a fixed shape's piece, a line, or nothing yet (the cell a
 * line's drag starts from, at the price of its shortest). */
type Plan = { kind: 'piece'; area: CellArea; turned: boolean; cost: number } | ({ kind: 'line' } & Line) | { kind: 'start'; at: Cell; cost: number };

/** Prep: buys a structure. A fixed shape's footprint follows the pointer, snapped to cells; R
 * turns it 90°; a click places it. Sandbags, roadblocks and trenches are lines, only ever
 * dragged: the pointer shows the cell a drag starts from, and a drag lays one from there
 * toward the pointer, at any angle (Shift: in steps of 15°), as long as the drag within its
 * bounds and the budget, paid per cell; a drag that starts at the end of one of the player's
 * lines of the same kind goes on from it. A click lays nothing. In the assault, for a squad of
 * engineers, it lays a line out for them to build instead: free, anywhere the enemy doesn't
 * hold (the sim says). A fixed piece is `placing` where it'd stand, so an ability's building
 * has its reach ringed before it's bought. */
export class BuildTool implements Tool {
  private turned = false;
  private snap = false;
  private hover: Vec2 | undefined;
  private press: Vec2 | undefined;
  private plan: Plan | undefined;
  private shape: Shape | undefined;
  private placing: Placing | undefined;

  constructor(
    readonly structure: number,
    readonly by: Builder = { kind: 'budget' },
  ) {}

  get kind(): ToolKind {
    return this.by.kind === 'engineers' ? 'construct' : 'build';
  }

  isTurned(): boolean {
    return this.turned;
  }

  /** The line being dragged, if any: how long (cells) and what it costs. */
  line(): { cells: number; cost: number } | undefined {
    return this.plan?.kind === 'line' ? { cells: this.plan.length, cost: this.plan.cost } : undefined;
  }

  onPointerDown(at: Vec2, context: ToolContext, modifiers?: Modifiers): Command[] {
    this.press = at;
    this.hover = at;
    this.snap = modifiers?.shift ?? false;
    this.refresh(context);
    return [];
  }

  onPointerMove(at: Vec2, context: ToolContext, modifiers?: Modifiers): void {
    this.hover = at;
    this.snap = modifiers?.shift ?? false;
    this.refresh(context);
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    if (!this.press) return [];
    this.hover = at;
    this.refresh(context);
    const plan = this.plan;
    this.press = undefined;
    this.refresh(context);
    if (!plan || plan.kind === 'start') return [];
    const layout: Layout = plan.kind === 'piece' ? { kind: 'piece', at: { x: plan.area.x, y: plan.area.y }, turned: plan.turned } : { kind: 'line', from: plan.from, to: plan.to };
    if (this.by.kind === 'engineers') return [{ player: PLAYER, order: { kind: 'construct', squad: this.by.squad, structure: this.structure, layout } }];
    return [{ player: PLAYER, order: { kind: 'build', structure: this.structure, layout } }];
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
    return { ...NO_PREVIEW, shape: this.shape, placing: this.placing };
  }

  /** The piece under the pointer, as turned; for a line, the line a drag lays, or the cell
   * it would start from. */
  private planAt(context: ToolContext): Plan | undefined {
    const def = context.catalog.structures[this.structure];
    if (!def || !this.hover) return undefined;
    if (def.shape.kind === 'fixed') {
      const { width, height } = structureSize(def, this.turned);
      const area = footprintAt(this.press ?? this.hover, width, height, context.cellSize);
      return { kind: 'piece', area, turned: this.turned, cost: def.cost };
    }
    // A drag goes on from an own line's end near where it starts.
    const pressed = cellOf(this.press ?? this.hover, context.cellSize);
    const start = lineEndNear(context.structures, this.structure, context.player, pressed) ?? pressed;
    if (!this.press || !isDrag(this.press, this.hover, context.cellSize)) return { kind: 'start', at: start, cost: cheapest(def) };
    const budget = this.by.kind === 'engineers' ? Number.POSITIVE_INFINITY : context.supplies;
    const line = lineAlong(def, this.press, this.hover, context.cellSize, budget, start, this.snap);
    return line && { kind: 'line', ...line };
  }

  private refresh(context: ToolContext): void {
    const plan = this.planAt(context);
    this.plan = plan;
    this.placing = plan?.kind === 'piece' ? { kind: 'structure', structure: this.structure, at: areaCenter(plan.area, context.cellSize) } : undefined;
    if (!plan) {
      this.shape = undefined;
      return;
    }
    // Engineers pay nothing, and build outside the deployment area too.
    const free = this.by.kind === 'engineers';
    const affordable = free || plan.cost <= context.supplies;
    if (plan.kind === 'piece') {
      const ok = affordable && (free || everyCell(plan.area, context.deployable));
      this.shape = { kind: 'footprint', area: plan.area, hint: ok ? 'ok' : 'blocked' };
      return;
    }
    if (plan.kind === 'start') {
      const ok = affordable && (free || context.deployable(plan.at.x, plan.at.y));
      this.shape = { kind: 'footprint', area: { ...plan.at, width: 1, height: 1 }, hint: ok ? 'ok' : 'blocked' };
      return;
    }
    const ok = affordable && (free || lineCells(plan.from, plan.to).every((c) => context.deployable(c.x, c.y)));
    this.shape = { kind: 'line', from: plan.from, to: plan.to, hint: ok ? 'ok' : 'blocked' };
  }
}
