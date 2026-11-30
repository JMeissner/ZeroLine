import { type Command, PLAYER, type Target, type Vec2 } from '../bridge/protocol';
import { lineEnd } from './geometry';
import { type Hint, NO_PREVIEW, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** The shortest drag that gives a line a heading, m (the sim's own limit). */
const HEADING_M = 0.5;

/**
 * The assault: aims one ability. An area ability's circle follows the pointer and a click
 * casts it there. A line ability: the press sets the start, dragging sets the heading (the
 * corridor's length is the ability's, not the drag's), and the release casts. The hint is
 * what the client can tell (points, readiness, the map's edge); the sim decides, and says
 * why when it refuses.
 */
export class TargetAbilityTool implements Tool {
  readonly kind = 'ability';
  private pointer: Vec2 | undefined;
  /** A line's start, while the button is held. */
  private from: Vec2 | undefined;
  private shape: Shape | undefined;

  constructor(readonly ability: number) {}

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const target = context.catalog.abilities[this.ability]?.target;
    if (!target) return [];
    if (target.kind === 'line') {
      this.from = at;
      this.shape = this.corridor(at, at, context);
      return [];
    }
    return [this.cast({ kind: 'point', at })];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    this.pointer = at;
    const target = context.catalog.abilities[this.ability]?.target;
    if (!target) return;
    if (target.kind === 'area') {
      this.shape = { kind: 'circle', center: at, radius: target.radius, hint: this.hint(at, context) };
    } else if (this.from) {
      this.shape = this.corridor(this.from, at, context);
    } else {
      this.shape = undefined;
    }
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const from = this.from;
    this.from = undefined;
    if (!from) return [];
    this.shape = undefined;
    if (Math.hypot(at.x - from.x, at.y - from.y) < HEADING_M) return [];
    if (context.catalog.abilities[this.ability]?.target.kind !== 'line') return [];
    return [this.cast({ kind: 'line', from, toward: at })];
  }

  onKey(key: string): Command[] {
    if (key === 'Escape') {
      this.from = undefined;
      this.shape = undefined;
    }
    return [];
  }

  update(context: ToolContext): void {
    if (this.pointer && !this.from) this.onPointerMove(this.pointer, context);
  }

  preview(): ToolPreview {
    return { ...NO_PREVIEW, shape: this.shape };
  }

  private cast(target: Target): Command {
    return { player: PLAYER, order: { kind: 'useAbility', ability: this.ability, target } };
  }

  /** The corridor from `from` toward `toward`, the ability's length (none without a heading). */
  private corridor(from: Vec2, toward: Vec2, context: ToolContext): Shape | undefined {
    const target = context.catalog.abilities[this.ability]?.target;
    if (target?.kind !== 'line' || Math.hypot(toward.x - from.x, toward.y - from.y) < HEADING_M) return undefined;
    const to = lineEnd(from, toward, target.length);
    return { kind: 'corridor', from, to, width: target.width, hint: this.hint(from, context) };
  }

  /** `ok` when the player can pay, the ability is ready and `at` is on the map. */
  private hint(at: Vec2, context: ToolContext): Hint {
    const cost = context.catalog.abilities[this.ability]?.cost ?? Infinity;
    const ready = context.abilities.find((a) => a.def === this.ability)?.readyInTicks === 0;
    const { cellSize, mapWidth, mapHeight } = context;
    const inside = at.x >= 0 && at.y >= 0 && at.x < mapWidth * cellSize && at.y < mapHeight * cellSize;
    return ready && inside && context.command.points >= cost ? 'ok' : 'blocked';
  }
}
