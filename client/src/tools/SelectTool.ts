import { type CellArea, type Command, PLAYER, type Place, type SquadRef, type StructureRef, type Vec2 } from '../bridge/protocol';
import { sameRef, type StructureView, type ZoneView } from '../bridge/snapshot';
import { cellOf, dragArea, everyCell, isDrag, relocatedArea } from './geometry';
import { destructibleAt, nearestSquad, structureAt, zoneAt } from './hitTest';
import type { Modifiers, OrderKind, Selection, Shape, Tool, ToolContext, ToolPreview } from './Tool';

/** What a click with a squad selected does there. */
type Click =
  | { kind: 'send'; to: Place }
  | { kind: 'wire'; bridge: number }
  /** An own site, for engineers in the assault: they go and build on at it. */
  | { kind: 'work'; site: StructureRef }
  | { kind: 'point'; order: 'advance' | 'assault'; to: Vec2 }
  /** Open ground, for a squad that holds a zone: the zone goes with it. */
  | { kind: 'relocate'; approach: 'advance' | 'assault'; to: Vec2; zone: ZoneView };

/**
 * The default tool. Click an own squad, structure or zone to select it. With a squad
 * selected (plan M10, Decision 10): click a zone (the context holds the zones shown: every
 * one in prep, the held ones in the battle) or a standing building, or drag a new zone, to
 * send it there; engineers: click a standing bridge to wire it; click open ground to
 * advance there, Shift-click to assault. A squad that holds a zone takes its zone along to
 * open ground (`relocate`, plan M11.3d, Decision 3). While a squad is selected an arrow
 * runs from it to the pointer, outlining where its zone would go when it's the only holder
 * (`blocked` outside the deployment area in prep). The squad panel's Assault arms the
 * next click to assault without Shift (`setNext`); it's back to advancing after that
 * order, or a new selection. Zoomed out, a click on an own map symbol selects its first
 * squad, and each click again the next one (never an order). Delete sells back the squad
 * or structure (in prep), or erases the zone; Escape clears. A selection that leaves the
 * picture is cleared.
 */
export class SelectTool implements Tool {
  readonly kind = 'select';
  private selection: Selection | undefined;
  private drag: { from: Vec2; to: Vec2; shift: boolean } | undefined;
  private shape: Shape | undefined;
  private next: 'advance' | 'assault' = 'advance';

  /** What a plain click on open ground orders the selected squad to do. */
  nextOrder(): 'advance' | 'assault' {
    return this.next;
  }

  setNext(order: 'advance' | 'assault'): void {
    this.next = order;
  }

  /** The selected squad, if one is. */
  selectedSquad(): Selection | undefined {
    return this.selection?.kind === 'squad' ? this.selection : undefined;
  }

  /** Selects a squad (the engineers a line was just laid out for). */
  selectSquad(ref: SquadRef): void {
    this.selection = { kind: 'squad', ref };
    this.shape = undefined;
  }

  onPointerDown(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): Command[] {
    // A map symbol (zoomed out): its first squad, or the next one after the selected.
    const symbol = context.symbols.find(({ box }) => at.x >= box.x && at.x < box.x + box.width && at.y >= box.y && at.y < box.y + box.height);
    if (symbol) {
      const selected = this.selectedSquad()?.ref;
      const i = symbol.squads.findIndex((r) => sameRef(r, selected));
      const ref = symbol.squads[(i + 1) % symbol.squads.length];
      if (ref) {
        if (!sameRef(ref, selected)) this.next = 'advance';
        this.selection = { kind: 'squad', ref };
        this.shape = undefined;
        return [];
      }
    }
    const squad = nearestSquad(
      context.squads.filter((s) => s.side === context.player),
      at,
    );
    if (squad) {
      if (!sameRef(this.selectedSquad()?.ref, squad.ref)) this.next = 'advance';
      this.selection = { kind: 'squad', ref: squad.ref };
      this.shape = undefined;
      return [];
    }
    if (this.selection?.kind === 'squad') {
      // A drag or a click orders it; see `onPointerUp`.
      this.drag = { from: at, to: at, shift: modifiers.shift };
      return [];
    }
    const own = <T extends { side: number }>(list: readonly T[]) => list.filter((x) => x.side === context.player);
    const structure = structureAt(own(context.structures), context.cellSize, at);
    const zone = zoneAt(context.zones, context.cellSize, at);
    this.selection = structure
      ? { kind: 'structure', ref: structure.ref }
      : zone
        ? { kind: 'zone', ref: zone.ref }
        : undefined;
    return [];
  }

  onPointerMove(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): void {
    const drag = this.drag;
    if (drag) drag.to = at;
    if (drag && isDrag(drag.from, at, context.cellSize)) {
      const area = dragArea(drag.from, at, context.cellSize, context.mapWidth, context.mapHeight);
      const ok = context.phase !== 'prep' || everyCell(area, context.deployable);
      this.shape = { kind: 'zone', area, hint: ok ? 'ok' : 'blocked' };
      return;
    }
    this.shape = this.arrow(at, context, drag?.shift ?? modifiers.shift);
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const drag = this.drag;
    this.drag = undefined;
    this.shape = undefined;
    const selected = this.selection;
    if (!drag || selected?.kind !== 'squad') return [];
    const squad = selected.ref;
    const click = this.click(drag.from, at, drag.shift, context);
    switch (click.kind) {
      case 'send':
        return [{ player: PLAYER, order: { kind: 'send', squad, to: click.to } }];
      case 'wire':
        return [{ player: PLAYER, order: { kind: 'wire', squad, bridge: click.bridge } }];
      case 'work':
        return [{ player: PLAYER, order: { kind: 'work', squad, site: click.site } }];
      case 'point':
        this.next = 'advance';
        return [{ player: PLAYER, order: { kind: click.order, squad, to: click.to } }];
      case 'relocate':
        this.next = 'advance';
        return [{ player: PLAYER, order: { kind: 'relocate', squad, to: click.to, approach: click.approach } }];
    }
  }

  onKey(key: string): Command[] {
    const selected = this.selection;
    if (key === 'Escape') {
      this.selection = undefined;
      this.drag = undefined;
      this.shape = undefined;
      return [];
    }
    if ((key !== 'Delete' && key !== 'Backspace') || !selected) return [];
    this.selection = undefined;
    this.shape = undefined;
    switch (selected.kind) {
      case 'squad':
        return [{ player: PLAYER, order: { kind: 'withdraw', squad: selected.ref } }];
      case 'zone':
        return [{ player: PLAYER, order: { kind: 'eraseZone', zone: selected.ref } }];
      case 'structure':
        return [{ player: PLAYER, order: { kind: 'removeStructure', structure: selected.ref } }];
    }
  }

  update(context: ToolContext): void {
    const s = this.selection;
    if (!s) return;
    const list: readonly { ref: { index: number; version: number } }[] =
      s.kind === 'squad' ? context.squads : s.kind === 'zone' ? context.zones : context.structures;
    if (!list.some((x) => sameRef(x.ref, s.ref))) {
      this.selection = undefined;
      this.shape = undefined;
    }
  }

  preview(): ToolPreview {
    return { selection: this.selection, shape: this.shape };
  }

  /** The arrow from the selected squad to `at`: what a click there would order. */
  private arrow(at: Vec2, context: ToolContext, shift: boolean): Shape | undefined {
    const selected = this.selection;
    if (selected?.kind !== 'squad') return undefined;
    const squad = context.squads.find((s) => sameRef(s.ref, selected.ref));
    if (!squad) return undefined;
    const click = this.click(at, at, shift, context);
    const order: OrderKind =
      click.kind === 'point' ? click.order : click.kind === 'relocate' ? click.approach : click.kind === 'wire' ? 'wire' : click.kind === 'work' ? 'build' : 'send';
    // A shared zone's new size depends on squad sizes the tool doesn't track: arrow only.
    const zone: CellArea | undefined =
      click.kind === 'relocate' && click.zone.squads === 1
        ? relocatedArea(click.zone.area, at, context.cellSize, context.mapWidth, context.mapHeight)
        : undefined;
    const cell = cellOf(at, context.cellSize);
    const toGround = click.kind === 'point' || click.kind === 'relocate';
    const outside = !context.deployable(cell.x, cell.y) || (zone !== undefined && !everyCell(zone, context.deployable));
    const blocked = toGround && context.phase === 'prep' && outside;
    return {
      kind: 'order',
      from: squad.centroid,
      to: at,
      order,
      bridge: click.kind === 'wire' ? click.bridge : undefined,
      zone,
      hint: blocked ? 'blocked' : 'ok',
    };
  }

  /** What a press at `from` and release at `to` orders the selected squad to do. */
  private click(from: Vec2, to: Vec2, shift: boolean, context: ToolContext): Click {
    const { cellSize } = context;
    if (isDrag(from, to, cellSize)) {
      return { kind: 'send', to: { kind: 'newZone', area: dragArea(from, to, cellSize, context.mapWidth, context.mapHeight) } };
    }
    const hit = destructibleAt(context.destructibles, cellSize, to);
    const def = hit === undefined ? undefined : context.destructibles[hit];
    const standing = hit !== undefined && !context.destroyed[hit];
    if (hit !== undefined && standing && def?.kind === 'building') {
      return { kind: 'send', to: { kind: 'building', building: hit } };
    }
    const selected = this.selection;
    const squad = selected?.kind === 'squad' ? context.squads.find((s) => sameRef(s.ref, selected.ref)) : undefined;
    const wires = squad !== undefined && context.catalog.units[squad.unit]?.wires === true;
    if (hit !== undefined && standing && def?.kind === 'bridge' && wires) return { kind: 'wire', bridge: hit };
    const builds = squad !== undefined && context.catalog.units[squad.unit]?.builds === true;
    if (builds && context.phase === 'assault') {
      const site = structureAt(
        context.structures.filter((s) => s.side === context.player && isSite(s)),
        cellSize,
        to,
      );
      if (site) return { kind: 'work', site: site.ref };
    }
    const zone = zoneAt(context.zones, cellSize, to);
    if (zone) return { kind: 'send', to: { kind: 'zone', zone: zone.ref } };
    const order = shift || this.next === 'assault' ? 'assault' : 'advance';
    const point = { x: to.x, y: to.y };
    const post = squad?.post;
    const held = post?.kind === 'zone' ? context.zones.find((z) => z.ref.index === post.index) : undefined;
    if (held) return { kind: 'relocate', approach: order, to: point, zone: held };
    return { kind: 'point', order, to: point };
  }
}

/** Whether a structure is a site still being built: fewer of its cells stand than it has. */
export function isSite(s: StructureView): boolean {
  if (s.shape.kind !== 'line') return false;
  return s.built < s.shape.last - s.shape.first + 1;
}
