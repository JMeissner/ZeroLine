import { type Command, PLAYER, type SquadRef, type Vec2 } from '../bridge/protocol';
import { sameSquad } from '../bridge/snapshot';
import { destructibleAt, nearestSquad } from './hitTest';
import { type Modifiers, NO_PREVIEW, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** Debug: click a squad to select it (either side, the ones in sight), then click to order
 * it: into a standing building (garrison), or to a point (advance; with Shift, assault). A
 * squad that's destroyed or goes out of sight is deselected. */
export class MoveSquadTool implements Tool {
  readonly kind = 'move';
  private selected: SquadRef | undefined;

  onPointerDown(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): Command[] {
    const hit = nearestSquad(context.squads, at);
    if (hit) {
      this.selected = hit.ref;
      return [];
    }
    const squad = this.selected;
    if (!squad) return [];
    const target = { x: at.x, y: at.y };
    const building = destructibleAt(context.destructibles, context.cellSize, at);
    if (building !== undefined && context.destructibles[building]?.kind === 'building' && !context.destroyed[building]) {
      return [{ player: PLAYER, order: { kind: 'debugGarrison', squad, building } }];
    }
    const kind = modifiers.shift ? 'debugAssault' : 'debugMoveSquad';
    return [{ player: PLAYER, order: { kind, squad, to: target } }];
  }

  onPointerMove(): void {}

  onPointerUp(): Command[] {
    return [];
  }

  onKey(key: string): Command[] {
    if (key === 'Escape') this.selected = undefined;
    return [];
  }

  update(context: ToolContext): void {
    if (this.selected && !context.squads.some((s) => sameSquad(s.ref, this.selected))) this.selected = undefined;
  }

  preview(): ToolPreview {
    return { ...NO_PREVIEW, selection: this.selected && { kind: 'squad', ref: this.selected } };
  }
}
