import { nearestEntry, wayIn } from '../bridge/planePath';
import { type Command, PLAYER, type SquadRef, type Target, type Vec2 } from '../bridge/protocol';
import { Side } from '../bridge/snapshot';
import { carrierAltitude, exposedSpans, knownThreats } from './airThreats';
import { lineEnd } from './geometry';
import { pickedSquad, squadToLift } from './lift';
import { PICK_RADIUS_M } from './hitTest';
import type { Aim, AimAsset, Hint, Shape, Tool, ToolContext, ToolPreview } from './Tool';

/** The shortest drag that gives a line a heading, m (the sim's own limit). */
const HEADING_M = 0.5;

/**
 * The assault: aims one ability. An area ability's circle follows the pointer and a click
 * casts it there. A line ability: the press sets the start, dragging sets the heading (the
 * corridor's length is the ability's, not the drag's), and the release casts. While it's
 * picked it shows the player's buildings the ability comes from, each gun's reach, and an
 * aircraft's way in: a plane's from its air entry, a drone's from its station (plan M15,
 * Decision 11). For an ability that flies, the known enemy AA that reaches its aircraft is
 * ringed, and the stretches of the way in they cover are marked (plan M19).
 *
 * A lift (plan M22) takes two clicks: an own squad on foot (or the one that was selected),
 * ringed under the pointer, then the spot; `back` goes from the second to the first.
 *
 * The hint is what the client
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

  /** `squad`: for a lift, the one already picked. */
  constructor(
    readonly ability: number,
    private squad?: SquadRef,
  ) {}

  /** What a lift's next click picks; none for any other ability. */
  step(context: ToolContext): 'squad' | 'spot' | undefined {
    if (context.catalog.abilities[this.ability]?.target.kind !== 'lift') return undefined;
    return pickedSquad(this.squad, context) ? 'spot' : 'squad';
  }

  /** Back from a lift's spot to picking its squad; whether there was a step to go back. */
  back(context: ToolContext): boolean {
    if (this.step(context) !== 'spot') return false;
    this.squad = undefined;
    this.update(context);
    return true;
  }

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const target = context.catalog.abilities[this.ability]?.target;
    if (!target) return [];
    if (target.kind === 'line') {
      this.from = at;
      this.shape = this.corridor(at, at, context);
      return [];
    }
    if (target.kind === 'lift') {
      const squad = pickedSquad(this.squad, context);
      if (squad) return [this.cast({ kind: 'lift', squad: squad.ref, to: at })];
      this.squad = squadToLift(at, context)?.ref;
      this.onPointerMove(at, context);
      return [];
    }
    return [this.cast({ kind: 'point', at })];
  }

  onPointerMove(at: Vec2, context: ToolContext): void {
    this.pointer = at;
    const target = context.catalog.abilities[this.ability]?.target;
    if (!target) return;
    if (target.kind === 'lift') {
      this.aimLift(at, target.radius, context);
      return;
    }
    this.aim = this.aimAt(context, undefined, target.kind === 'area' ? at : undefined);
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
    else if (!this.pointer) this.aim = this.aimAt(context, undefined, undefined);
  }

  preview(): ToolPreview {
    return { selection: this.squad && { kind: 'squads', refs: [this.squad] }, shape: this.shape, aim: this.aim };
  }

  /** A lift under the pointer: the squad it would pick, ringed, or with one picked the spot,
   * and the way from the helipad to the squad and on. */
  private aimLift(at: Vec2, radius: number, context: ToolContext): void {
    const squad = pickedSquad(this.squad, context);
    if (!squad) {
      this.squad = undefined;
      const under = squadToLift(at, context);
      this.aim = this.aimAt(context, undefined, undefined);
      this.shape = { kind: 'circle', center: under?.centroid ?? at, radius: under ? radius / 2 : PICK_RADIUS_M, hint: under ? 'ok' : 'blocked' };
      return;
    }
    this.aim = this.aimAt(context, undefined, squad.centroid, at);
    this.shape = { kind: 'circle', center: at, radius: radius / 2, hint: this.hint(at, context) };
  }

  private cast(target: Target): Command {
    return { player: PLAYER, order: { kind: 'useAbility', ability: this.ability, target } };
  }

  /** The corridor from `from` toward `toward`, the ability's length (none without a heading). */
  private corridor(from: Vec2, toward: Vec2, context: ToolContext): Shape | undefined {
    const target = context.catalog.abilities[this.ability]?.target;
    if (target?.kind !== 'line' || Math.hypot(toward.x - from.x, toward.y - from.y) < HEADING_M) return undefined;
    const to = lineEnd(from, toward, target.length);
    this.aim = this.aimAt(context, { from, to }, undefined);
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

  /** The buildings; for a plane its way in onto `run` (once there's one) or over `point`,
   * a missile's (or a circling carrier's) straight onto `point`, and the air entries; for a drone its way from the
   * nearest station that could send it to `point` (a lift's on from there, to `then`); and
   * the known enemy AA along it. */
  private aimAt(context: ToolContext, run: { from: Vec2; to: Vec2 } | undefined, point: Vec2 | undefined, then?: Vec2): Aim {
    const def = context.catalog.abilities[this.ability];
    const entries = context.catalog.mission.abilities[context.player === Side.Attacker ? 'attacker' : 'defender'].airEntries.map((e) => e.at);
    const approach = def?.approach;
    const plane = approach?.kind === 'airEntry';
    const assets = ownAssets(this.ability, context);
    let path: Vec2[] | undefined;
    if (approach?.kind === 'airEntry' && (run || point)) {
      const onto = run ? { run } : { point: point! };
      const entry = nearestEntry(entries, run?.from ?? point!);
      const missile = def?.carrier ? context.catalog.aircraft[def.carrier.aircraft]?.airframe === 'missile' : false;
      // A carrier that circles over its target (an AWACS, fighters: plan M21) flies straight
      // there, as a missile does.
      const straight = missile || (def?.stationSeconds ?? 0) > 0;
      path = entry ? wayIn(entry, onto, approach.speed * (def?.warning ?? 0), straight) : undefined;
    } else if (def?.carrier && (approach?.kind === 'asset' || approach?.kind === 'takeoff') && point) {
      const home = nearestAsset(assets, then ?? point);
      path = home ? [home, point, ...(then ? [then] : [])] : undefined;
    }
    const altitude = carrierAltitude(context.catalog, this.ability);
    const threats =
      altitude === undefined ? [] : knownThreats(context.squads, context.structures, context.catalog, context.player, context.cellSize, altitude);
    const exposed = path ? exposedSpans(path, threats) : [];
    return { assets, path, entries: plane ? entries : [], threats, exposed };
  }
}

/** The nearest of the buildings that could fire now (else of all of them) to `at`. */
function nearestAsset(assets: readonly AimAsset[], at: Vec2): Vec2 | undefined {
  const usable = assets.filter((a) => a.usable);
  let best: Vec2 | undefined;
  let bestD = Infinity;
  for (const a of usable.length > 0 ? usable : assets) {
    const d = Math.hypot(a.at.x - at.x, a.at.y - at.y);
    if (d < bestD) [best, bestD] = [a.at, d];
  }
  return best;
}

/** The player's standing buildings `ability` is cast from, each as it stands for `ability`
 * (one building's abilities reload apart: plan M20). */
export function ownAssets(ability: number, context: ToolContext): AimAsset[] {
  const assets = context.catalog.abilities[ability]?.assets;
  if (!assets) return [];
  const range = assets.reach.kind === 'within' ? assets.reach.range : undefined;
  const cs = context.cellSize;
  return context.structures.flatMap((s) => {
    const asset = s.side === context.player && assets.structures.includes(s.def) ? s.uses.find((u) => u.def === ability) : undefined;
    return asset ? [{ s, asset }] : [];
  })
    .map(({ s, asset }) => {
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
