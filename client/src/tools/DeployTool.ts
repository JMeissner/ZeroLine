import { type CellArea, type Command, PLAYER, type Place, type Vec2 } from '../bridge/protocol';
import { areaCenter, cellOf, dragArea, everyCell, isDrag } from './geometry';
import { destructibleAt, zoneAt } from './hitTest';
import { NO_PREVIEW, type Placing, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** The shortest drag that gives an emplaced gun a facing, m (the sim's minimum). */
export const FACING_M = 0.5;

/** Buys a squad of one unit: in prep it stands where it's put (`deploy`), in the assault it
 * comes from the command post (`recruit`, plan M24). Drag to draw a new zone for it; click in
 * an own zone to add it there, or on a standing building to garrison it; in the assault, a
 * click on open ground sends it to that point. An emplaced gun (the AT gun) is placed
 * instead: press where it stands and drag the way it faces, its field of fire shown.
 * Where the squad would stand (the pointer, a new zone's middle, the gun) is `placing`, so
 * its sight and range are ringed before it's bought. */
export class DeployTool implements Tool {
  private drag: { from: Vec2; to: Vec2 } | undefined;
  private shape: Shape | undefined;
  private placing: Placing | undefined;

  constructor(
    readonly unit: number,
    readonly kind: 'deploy' | 'recruit' = 'deploy',
  ) {}

  onPointerDown(at: Vec2): Command[] {
    this.drag = { from: at, to: at };
    this.placing = this.at(at, undefined);
    return [];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    if (!this.drag) {
      this.placing = this.at(at, undefined);
      return;
    }
    this.drag.to = at;
    const { from } = this.drag;
    if (emplaced(this.unit, context)) {
      const facing = faced(from, at);
      this.shape = facing ? this.arcShape(from, at, context) : undefined;
      this.placing = this.at(from, facing ? at : undefined);
      return;
    }
    if (isDrag(from, at, context.cellSize)) {
      this.shape = this.zoneShape(from, at, context);
      const area = dragArea(from, at, context.cellSize, context.mapWidth, context.mapHeight);
      this.placing = this.at(areaCenter(area, context.cellSize), undefined);
      return;
    }
    this.shape = undefined;
    this.placing = this.at(from, undefined);
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const drag = this.drag;
    this.drag = undefined;
    this.shape = undefined;
    this.placing = this.at(at, undefined);
    if (!drag) return [];
    const to = this.place(drag.from, at, context);
    return to ? [{ player: PLAYER, order: { kind: this.kind, unit: this.unit, to } }] : [];
  }

  onKey(key: string): Command[] {
    if (key === 'Escape') {
      this.drag = undefined;
      this.shape = undefined;
      this.placing = undefined;
    }
    return [];
  }

  update(): void {}

  preview(): ToolPreview {
    return { ...NO_PREVIEW, shape: this.shape, placing: this.placing };
  }

  private at(at: Vec2, toward: Vec2 | undefined): Placing {
    return { kind: 'unit', unit: this.unit, at, toward };
  }

  private place(from: Vec2, to: Vec2, context: ToolContext): Place | undefined {
    if (emplaced(this.unit, context)) return faced(from, to) ? { kind: 'emplacement', at: from, toward: to } : undefined;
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
    return this.kind === 'recruit' ? { kind: 'point', at: { x: to.x, y: to.y } } : undefined;
  }

  /** Whether the squad may stand on every cell of `area` as far as the tool knows: in prep,
   * inside the deployment area. */
  private allowed(area: CellArea, context: ToolContext): boolean {
    return this.kind === 'recruit' || everyCell(area, context.deployable);
  }

  private zoneShape(from: Vec2, to: Vec2, context: ToolContext): Shape {
    const area = dragArea(from, to, context.cellSize, context.mapWidth, context.mapHeight);
    const cost = context.catalog.units[this.unit]?.cost ?? 0;
    const ok = cost <= context.supplies && this.allowed(area, context);
    return { kind: 'zone', area, hint: ok ? 'ok' : 'blocked' };
  }

  /** The gun's field of fire from where it'd stand, the way the drag points. */
  private arcShape(from: Vec2, to: Vec2, context: ToolContext): Shape {
    const unit = context.catalog.units[this.unit];
    const arc = unit?.mobility.kind === 'emplaced' ? unit.mobility.arc : 360;
    const range = context.catalog.weapons[unit?.weapon ?? -1]?.range ?? 0;
    const cell = cellOf(from, context.cellSize);
    const ok = (unit?.cost ?? 0) <= context.supplies && this.allowed({ ...cell, width: 1, height: 1 }, context);
    return { kind: 'arc', center: from, toward: to, arc, range, hint: ok ? 'ok' : 'blocked' };
  }
}

/** Whether `unit` is placed facing a way rather than sent to a place. */
function emplaced(unit: number, context: ToolContext): boolean {
  return context.catalog.units[unit]?.mobility.kind === 'emplaced';
}

/** Whether a drag from `from` to `to` is long enough to give a facing. */
function faced(from: Vec2, to: Vec2): boolean {
  return Math.hypot(to.x - from.x, to.y - from.y) >= FACING_M;
}
