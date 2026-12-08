import { nearestEntry, planePath } from '../bridge/planePath';
import { type Command, PLAYER, type Target, type Vec2 } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { lineEnd } from './geometry';
import { type Aim, type AimAsset, type Hint, NO_PREVIEW, type Shape, type Tool, type ToolContext, type ToolPreview } from './Tool';

/** The shortest drag that gives a line a heading, m (the sim's own limit). */
const HEADING_M = 0.5;

/**
 * The assault: aims one ability. An area ability's circle follows the pointer and a click
 * casts it there. A line ability: the press sets the start, dragging sets the heading (the
 * corridor's length is the ability's, not the drag's), and the release casts. While it's
 * picked it shows the player's buildings the ability comes from, each gun's reach, and a
 * plane's way in from its air entry (plan M15, Decision 11). The hint is what the client
 * can tell (points, readiness, a building that reaches, the map's edge); the sim decides,
 * and says why when it refuses.
 */
export class TargetAbilityTool implements Tool {
  readonly kind = 'ability';
  private pointer: Vec2 | undefined;
  /** A line's start, while the button is held. */
  private from: Vec2 | undefined;
  private shape: Shape | undefined;
  private aim: Aim | undefined;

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
    this.aim = this.aimAt(context, undefined);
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
    else if (!this.pointer) this.aim = this.aimAt(context, undefined);
  }

  preview(): ToolPreview {
    return { ...NO_PREVIEW, shape: this.shape, aim: this.aim };
  }

  private cast(target: Target): Command {
    return { player: PLAYER, order: { kind: 'useAbility', ability: this.ability, target } };
  }

  /** The corridor from `from` toward `toward`, the ability's length (none without a heading). */
  private corridor(from: Vec2, toward: Vec2, context: ToolContext): Shape | undefined {
    const target = context.catalog.abilities[this.ability]?.target;
    if (target?.kind !== 'line' || Math.hypot(toward.x - from.x, toward.y - from.y) < HEADING_M) return undefined;
    const to = lineEnd(from, toward, target.length);
    this.aim = this.aimAt(context, { from, to });
    return { kind: 'corridor', from, to, width: target.width, hint: this.hint(from, context) };
  }

  /** `ok` when the player can pay, the ability is ready, a building of its own reaches `at`
   * (if it's cast from them) and `at` is on the map. */
  private hint(at: Vec2, context: ToolContext): Hint {
    const def = context.catalog.abilities[this.ability];
    const cost = def?.cost ?? Infinity;
    const ready = context.abilities.find((a) => a.def === this.ability)?.readyInTicks === 0;
    const { cellSize, mapWidth, mapHeight } = context;
    const inside = at.x >= 0 && at.y >= 0 && at.x < mapWidth * cellSize && at.y < mapHeight * cellSize;
    const reached = !def?.assets || ownAssets(this.ability, context).some((a) => a.usable && (a.range === undefined || Math.hypot(at.x - a.at.x, at.y - a.at.y) <= a.range));
    return ready && inside && reached && context.command.points >= cost ? 'ok' : 'blocked';
  }

  /** The buildings, and for a plane its way in onto `run` (once there's one) and the air
   * entries. */
  private aimAt(context: ToolContext, run: { from: Vec2; to: Vec2 } | undefined): Aim {
    const def = context.catalog.abilities[this.ability];
    const entries = context.catalog.mission.abilities[context.player === Side.Attacker ? 'attacker' : 'defender'].airEntries.map((e) => e.at);
    const approach = def?.approach;
    const plane = approach?.kind === 'airEntry';
    const entry = plane && run ? nearestEntry(entries, run.from) : undefined;
    const path = entry && run && approach?.kind === 'airEntry' ? planePath(entry, run.from, run.to, approach.speed * (def?.warning ?? 0)) : undefined;
    return { assets: ownAssets(this.ability, context), path, entries: plane ? entries : [] };
  }
}

/** The player's standing buildings `ability` is cast from. */
export function ownAssets(ability: number, context: ToolContext): AimAsset[] {
  const assets = context.catalog.abilities[ability]?.assets;
  if (!assets) return [];
  const range = assets.reach.kind === 'within' ? assets.reach.range : undefined;
  const cs = context.cellSize;
  return context.structures
    .filter((s) => s.side === context.player && s.asset && assets.structures.includes(s.def))
    .map((s) => {
      const asset = s.asset!;
      const { x, y, width, height } = s.area;
      return {
        at: { x: (x + width / 2) * cs, y: (y + height / 2) * cs },
        half: (Math.max(width, height) * cs) / 2,
        range,
        usable: asset.readyInTicks === 0 && asset.ammo !== 0,
        readyInTicks: asset.readyInTicks,
        ammo: asset.ammo,
      };
    });
}
