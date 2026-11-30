import { type Command, PLAYER, type Vec2 } from '../bridge/protocol';
import { destructibleAt } from './hitTest';
import { NO_PREVIEW, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** Debug: click a bridge or building to blow it up. The sim rejects one already destroyed. */
export class DemolishTool implements Tool {
  readonly kind = 'demolish';

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const target = destructibleAt(context.destructibles, context.cellSize, at);
    if (target === undefined) return [];
    return [{ player: PLAYER, order: { kind: 'debugDemolish', target } }];
  }

  onPointerMove(): void {}

  onPointerUp(): Command[] {
    return [];
  }

  onKey(): Command[] {
    return [];
  }

  update(): void {}

  preview(): ToolPreview {
    return NO_PREVIEW;
  }
}
