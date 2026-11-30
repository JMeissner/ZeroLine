import { type Command, PLAYER, type Place, type Vec2 } from '../bridge/protocol';
import { dragArea, everyCell, isDrag } from './geometry';
import { destructibleAt, zoneAt } from './hitTest';
import { NO_PREVIEW, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** Prep: buys a squad of one unit. Drag to draw a new zone for it; click in an own zone to
 * add it there, or on a standing building to garrison it. */
export class DeployTool implements Tool {
  readonly kind = 'deploy';
  private drag: { from: Vec2; to: Vec2 } | undefined;
  private shape: Shape | undefined;

  constructor(readonly unit: number) {}

  onPointerDown(at: Vec2): Command[] {
    this.drag = { from: at, to: at };
    return [];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    if (!this.drag) return;
    this.drag.to = at;
    this.shape = isDrag(this.drag.from, at, context.cellSize) ? this.zoneShape(this.drag.from, at, context) : undefined;
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const drag = this.drag;
    this.drag = undefined;
    this.shape = undefined;
    if (!drag) return [];
    const to = this.place(drag.from, at, context);
    return to ? [{ player: PLAYER, order: { kind: 'deploy', unit: this.unit, to } }] : [];
  }

  onKey(key: string): Command[] {
    if (key === 'Escape') {
      this.drag = undefined;
      this.shape = undefined;
    }
    return [];
  }

  update(): void {}

  preview(): ToolPreview {
    return { ...NO_PREVIEW, shape: this.shape };
  }

  private place(from: Vec2, to: Vec2, context: ToolContext): Place | undefined {
    const { cellSize } = context;
    if (isDrag(from, to, cellSize)) {
      return { kind: 'newZone', area: dragArea(from, to, cellSize, context.mapWidth, context.mapHeight) };
    }
    const zone = zoneAt(context.zones, cellSize, to);
    if (zone) return { kind: 'zone', zone: zone.ref };
    const building = destructibleAt(context.destructibles, cellSize, to);
    if (building !== undefined && context.destructibles[building]?.kind === 'building' && !context.destroyed[building]) {
      return { kind: 'building', building };
    }
    return undefined;
  }

  private zoneShape(from: Vec2, to: Vec2, context: ToolContext): Shape {
    const area = dragArea(from, to, context.cellSize, context.mapWidth, context.mapHeight);
    const cost = context.catalog.units[this.unit]?.cost ?? 0;
    const ok = cost <= context.budget && everyCell(area, context.deployable);
    return { kind: 'zone', area, hint: ok ? 'ok' : 'blocked' };
  }
}
