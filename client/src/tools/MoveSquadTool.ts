import { type Command, PLAYER, type SquadRef, type Vec2 } from '../bridge/protocol';
import { nearestSquad } from './hitTest';
import type { Tool, ToolContext, ToolPreview } from './Tool';

/** Debug: click a squad to select it, then click elsewhere to send it there. Either side. */
export class MoveSquadTool implements Tool {
  readonly kind = 'move';
  private selected: SquadRef | undefined;

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const hit = nearestSquad(context.squads, at);
    if (hit) {
      this.selected = hit.ref;
      return [];
    }
    if (!this.selected) return [];
    return [{ player: PLAYER, order: { kind: 'debugMoveSquad', squad: this.selected, to: { x: at.x, y: at.y } } }];
  }

  onKey(key: string): void {
    if (key === 'Escape') this.selected = undefined;
  }

  preview(): ToolPreview {
    return { selected: this.selected };
  }
}
