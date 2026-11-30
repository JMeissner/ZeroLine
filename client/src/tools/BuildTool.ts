import { type CellArea, type Command, PLAYER, type Vec2 } from '../bridge/protocol';
import { everyCell, footprintAt } from './geometry';
import { NO_PREVIEW, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** Prep: buys a structure. Its footprint follows the pointer, snapped to cells; R turns it
 * 90°; a click places it. */
export class BuildTool implements Tool {
  readonly kind = 'build';
  private turned = false;
  private hover: Vec2 | undefined;
  private shape: Shape | undefined;

  constructor(readonly structure: number) {}

  isTurned(): boolean {
    return this.turned;
  }

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const area = this.footprint(at, context);
    if (!area) return [];
    const order = { kind: 'build', structure: this.structure, at: { x: area.x, y: area.y }, turned: this.turned } as const;
    return [{ player: PLAYER, order }];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    this.hover = at;
    this.refresh(context);
  }

  onPointerUp(): Command[] {
    return [];
  }

  onKey(key: string, context: ToolContext): Command[] {
    if (key === 'r' || key === 'R') {
      this.turned = !this.turned;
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

  private footprint(at: Vec2, context: ToolContext): CellArea | undefined {
    const def = context.catalog.structures[this.structure];
    if (!def) return undefined;
    const [width, height] = this.turned ? [def.height, def.width] : [def.width, def.height];
    return footprintAt(at, width, height, context.cellSize);
  }

  private refresh(context: ToolContext): void {
    const area = this.hover && this.footprint(this.hover, context);
    if (!area) {
      this.shape = undefined;
      return;
    }
    const cost = context.catalog.structures[this.structure]?.cost ?? 0;
    const ok = cost <= context.budget && everyCell(area, context.deployable);
    this.shape = { kind: 'footprint', area, hint: ok ? 'ok' : 'blocked' };
  }
}
