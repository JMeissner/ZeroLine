import { type CellArea, type Command, PLAYER, type Place, type SquadRef, type StructureRef, type Vec2 } from '../bridge/protocol';
import { sameRef, type SquadView, type StructureView, type ZoneView } from '../bridge/snapshot';
import { cellOf, dragArea, everyCell, isDrag, relocatedArea, splitArea } from './geometry';
import { destructibleAt, nearestSquad, squadsIn, structureAt, zoneAt } from './hitTest';
import type { Modifiers, OrderKind, Selection, Shape, Tool, ToolContext, ToolPreview } from './Tool';

/** What an order at a point does for one squad. */
type Click =
  | { kind: 'send'; to: Place }
  | { kind: 'wire'; bridge: number }
  /** An own site, for engineers in the assault: they go and build on at it. */
  | { kind: 'work'; site: StructureRef }
  | { kind: 'point'; order: 'advance' | 'assault'; to: Vec2 }
  /** Open ground, for a squad that holds a zone: the zone goes with it. */
  | { kind: 'relocate'; approach: 'advance' | 'assault'; to: Vec2; zone: ZoneView };

/** A button held down: the left one picking (a click, or a window once it drags), the left
 * one placing the armed Assault, or the right one with Ctrl drawing a zone. */
type Press =
  | { kind: 'pick'; from: Vec2; to: Vec2 }
  | { kind: 'armed' }
  | { kind: 'zone'; from: Vec2; to: Vec2 };

/**
 * The default tool. The left button selects, the right button orders.
 *
 * Left: click an own squad to select it (zoomed out, a click on an own map symbol selects
 * its first squad, and each click again the next one); drag a window to select every own
 * squad inside it (an empty window keeps the selection); click an own structure or zone to
 * select it; click empty ground to deselect. With Assault armed (the squad panel), the
 * next left click is the order instead, and it's back to advancing after it.
 *
 * Right (`order`): every selected squad gets the order for that point (plan M10, Decision
 * 10): a zone or a standing building sends it there; engineers wire a standing bridge and,
 * in the assault, build on at an own site; open ground advances, Shift assaults. A squad
 * that holds a zone takes its zone along to open ground (`relocate`, plan M11.3d, Decision
 * 3). A group keeps its spacing: each squad goes to the point moved by how far it stands
 * from the group's middle. With Ctrl, a right drag draws a new zone (`orderDown`), cut into
 * one strip per squad. A right drag without Ctrl is the camera's.
 *
 * While squads are selected an arrow runs from them to the pointer, outlining where a lone
 * squad's zone would go when it's the only holder (`blocked` outside the deployment area in
 * prep). Delete sells back the squads or structure (in prep), or erases the zone; Escape
 * clears. A selection that leaves the picture is cleared.
 */
export class SelectTool implements Tool {
  readonly kind = 'select';
  private selection: Selection | undefined;
  private press: Press | undefined;
  private shape: Shape | undefined;
  private next: 'advance' | 'assault' = 'advance';

  /** What a plain order on open ground gives the selected squads. */
  nextOrder(): 'advance' | 'assault' {
    return this.next;
  }

  setNext(order: 'advance' | 'assault'): void {
    this.next = order;
  }

  /** The selected squads (none when something else, or nothing, is selected). */
  selectedSquads(): readonly SquadRef[] {
    return this.selection?.kind === 'squads' ? this.selection.refs : [];
  }

  /** Selects one squad (the engineers a line was just laid out for). */
  selectSquad(ref: SquadRef): void {
    this.selectSquads([ref]);
  }

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    this.press = this.next === 'assault' && this.squads(context).length > 0 ? { kind: 'armed' } : { kind: 'pick', from: at, to: at };
    return [];
  }

  /** A right press with Ctrl: the start of a zone for the selected squads. */
  orderDown(at: Vec2, context: ToolContext, modifiers: Modifiers): void {
    if (modifiers.ctrl && this.selectedSquads().length > 0) this.press = { kind: 'zone', from: at, to: at };
    this.onPointerMove(at, context, modifiers);
  }

  onPointerMove(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): void {
    const press = this.press;
    if (press?.kind === 'pick') {
      press.to = at;
      if (isDrag(press.from, at, context.cellSize)) {
        this.shape = { kind: 'window', from: press.from, to: at };
        return;
      }
    }
    if (press?.kind === 'zone') {
      press.to = at;
      if (isDrag(press.from, at, context.cellSize)) {
        const area = dragArea(press.from, at, context.cellSize, context.mapWidth, context.mapHeight);
        const ok = context.phase !== 'prep' || everyCell(area, context.deployable);
        this.shape = { kind: 'zone', area, hint: ok ? 'ok' : 'blocked' };
        return;
      }
    }
    this.shape = this.arrow(at, context, modifiers.shift);
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const press = this.press;
    if (press?.kind === 'zone') return [];
    this.press = undefined;
    this.shape = undefined;
    if (press?.kind === 'armed') {
      const commands = this.orders(at, false, context);
      this.next = 'advance';
      return commands;
    }
    if (!press) return [];
    if (isDrag(press.from, at, context.cellSize)) {
      const own = squadsIn(this.own(context), press.from, at);
      if (own.length > 0) this.selectSquads(own.map((s) => s.ref));
      return [];
    }
    this.pick(at, context);
    return [];
  }

  /** A right click (or the end of a Ctrl drag) at `at`: the selected squads' orders. */
  order(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): Command[] {
    const press = this.press;
    this.press = undefined;
    this.shape = undefined;
    if (press?.kind === 'zone' && isDrag(press.from, at, context.cellSize)) {
      const area = dragArea(press.from, at, context.cellSize, context.mapWidth, context.mapHeight);
      return this.newZones(area, context);
    }
    return this.orders(at, modifiers.shift, context);
  }

  onKey(key: string): Command[] {
    const selected = this.selection;
    if (key === 'Escape') {
      this.selection = undefined;
      this.press = undefined;
      this.shape = undefined;
      return [];
    }
    if ((key !== 'Delete' && key !== 'Backspace') || !selected) return [];
    this.selection = undefined;
    this.shape = undefined;
    switch (selected.kind) {
      case 'squads':
        return selected.refs.map((squad) => ({ player: PLAYER, order: { kind: 'withdraw', squad } }));
      case 'zone':
        return [{ player: PLAYER, order: { kind: 'eraseZone', zone: selected.ref } }];
      case 'structure':
        return [{ player: PLAYER, order: { kind: 'removeStructure', structure: selected.ref } }];
    }
  }

  update(context: ToolContext): void {
    const s = this.selection;
    if (!s) return;
    if (s.kind === 'squads') {
      const kept = s.refs.filter((ref) => context.squads.some((x) => sameRef(x.ref, ref)));
      if (kept.length === s.refs.length) return;
      if (kept.length > 0) this.selection = { kind: 'squads', refs: kept };
      else this.clear();
      return;
    }
    const list: readonly { ref: { index: number; version: number } }[] = s.kind === 'zone' ? context.zones : context.structures;
    if (!list.some((x) => sameRef(x.ref, s.ref))) this.clear();
  }

  preview(): ToolPreview {
    return { selection: this.selection, shape: this.shape };
  }

  private clear(): void {
    this.selection = undefined;
    this.shape = undefined;
  }

  private selectSquads(refs: readonly SquadRef[]): void {
    const before = this.selectedSquads();
    const same = refs.length === before.length && refs.every((r, i) => sameRef(r, before[i]));
    if (!same) this.next = 'advance';
    this.selection = { kind: 'squads', refs };
    this.shape = undefined;
  }

  private own(context: ToolContext): SquadView[] {
    return context.squads.filter((s) => s.side === context.player);
  }

  /** A left click at `at`: what's there is the selection. */
  private pick(at: Vec2, context: ToolContext): void {
    // A map symbol (zoomed out): its first squad, or the next one after the selected.
    const symbol = context.symbols.find(({ box }) => at.x >= box.x && at.x < box.x + box.width && at.y >= box.y && at.y < box.y + box.height);
    if (symbol) {
      const selected = this.selectedSquads();
      const i = selected.length === 1 ? symbol.squads.findIndex((r) => sameRef(r, selected[0])) : -1;
      const ref = symbol.squads[(i + 1) % symbol.squads.length];
      if (ref) {
        this.selectSquads([ref]);
        return;
      }
    }
    const squad = nearestSquad(this.own(context), at);
    if (squad) {
      this.selectSquads([squad.ref]);
      return;
    }
    const own = <T extends { side: number }>(list: readonly T[]) => list.filter((x) => x.side === context.player);
    const structure = structureAt(own(context.structures), context.cellSize, at);
    const zone = zoneAt(context.zones, context.cellSize, at);
    this.selection = structure ? { kind: 'structure', ref: structure.ref } : zone ? { kind: 'zone', ref: zone.ref } : undefined;
  }

  /** The selected squads that are still there; in a group, only those that move. */
  private squads(context: ToolContext): SquadView[] {
    const refs = this.selectedSquads();
    const found = context.squads.filter((s) => refs.some((r) => sameRef(r, s.ref)));
    if (found.length < 2) return found;
    return found.filter((s) => context.catalog.units[s.unit]?.mobility.kind !== 'emplaced');
  }

  /** Each selected squad's order for a point at `at`. */
  private orders(at: Vec2, shift: boolean, context: ToolContext): Command[] {
    const squads = this.squads(context);
    const middle = centroidOf(squads);
    return squads.map((squad): Command => {
      const click = spreadClick(this.click(squad, at, shift, context), squad, middle, context);
      if (click.kind === 'point' || click.kind === 'relocate') this.next = 'advance';
      const ref = squad.ref;
      switch (click.kind) {
        case 'send':
          return { player: PLAYER, order: { kind: 'send', squad: ref, to: click.to } };
        case 'wire':
          return { player: PLAYER, order: { kind: 'wire', squad: ref, bridge: click.bridge } };
        case 'work':
          return { player: PLAYER, order: { kind: 'work', squad: ref, site: click.site } };
        case 'point':
          return { player: PLAYER, order: { kind: click.order, squad: ref, to: click.to } };
        case 'relocate':
          return { player: PLAYER, order: { kind: 'relocate', squad: ref, to: click.to, approach: click.approach } };
      }
    });
  }

  /** A dragged zone: one strip of it per selected squad, in the order they stand along it. */
  private newZones(area: CellArea, context: ToolContext): Command[] {
    const along = area.width >= area.height ? 'x' : 'y';
    const squads = this.squads(context).sort((a, b) => a.centroid[along] - b.centroid[along]);
    const strips = splitArea(area, squads.length);
    return squads.flatMap((squad, i): Command[] => {
      const strip = strips[Math.min(i, strips.length - 1)];
      return strip ? [{ player: PLAYER, order: { kind: 'send', squad: squad.ref, to: { kind: 'newZone', area: strip } } }] : [];
    });
  }

  /** The arrow from the selected squads to `at`: what a right click there would order. */
  private arrow(at: Vec2, context: ToolContext, shift: boolean): Shape | undefined {
    const squads = this.squads(context);
    const lead = squads[0];
    if (!lead) return undefined;
    const lone = squads.length === 1;
    const middle = centroidOf(squads);
    const click = this.click(lead, at, shift, context);
    const order: OrderKind =
      click.kind === 'point' ? click.order : click.kind === 'relocate' ? click.approach : click.kind === 'wire' ? 'wire' : click.kind === 'work' ? 'build' : 'send';
    // A shared zone's new size depends on squad sizes the tool doesn't track: arrow only.
    const zone: CellArea | undefined =
      lone && click.kind === 'relocate' && click.zone.squads === 1
        ? relocatedArea(click.zone.area, at, context.cellSize, context.mapWidth, context.mapHeight)
        : undefined;
    const cell = cellOf(at, context.cellSize);
    const toGround = click.kind === 'point' || click.kind === 'relocate';
    const outside = !context.deployable(cell.x, cell.y) || (zone !== undefined && !everyCell(zone, context.deployable));
    const blocked = toGround && context.phase === 'prep' && outside;
    return {
      kind: 'order',
      from: middle,
      to: at,
      order,
      bridge: click.kind === 'wire' ? click.bridge : undefined,
      zone,
      hint: blocked ? 'blocked' : 'ok',
    };
  }

  /** What an order at `to` gives `squad`. */
  private click(squad: SquadView, to: Vec2, shift: boolean, context: ToolContext): Click {
    const { cellSize } = context;
    const hit = destructibleAt(context.destructibles, cellSize, to);
    const def = hit === undefined ? undefined : context.destructibles[hit];
    const standing = hit !== undefined && !context.destroyed[hit];
    if (hit !== undefined && standing && def?.kind === 'building') {
      return { kind: 'send', to: { kind: 'building', building: hit } };
    }
    const unit = context.catalog.units[squad.unit];
    if (hit !== undefined && standing && def?.kind === 'bridge' && unit?.wires === true) return { kind: 'wire', bridge: hit };
    if (unit?.builds === true && context.phase === 'assault') {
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
    const post = squad.post;
    const held = post.kind === 'zone' ? context.zones.find((z) => z.ref.index === post.index) : undefined;
    if (held) return { kind: 'relocate', approach: order, to: point, zone: held };
    return { kind: 'point', order, to: point };
  }
}

/** The middle of the squads' centroids. */
function centroidOf(squads: readonly SquadView[]): Vec2 {
  if (squads.length === 0) return { x: 0, y: 0 };
  const sum = squads.reduce((s, q) => ({ x: s.x + q.centroid.x, y: s.y + q.centroid.y }), { x: 0, y: 0 });
  return { x: sum.x / squads.length, y: sum.y / squads.length };
}

/** An order to open ground for `squad` of a group whose middle is `middle`: the point moved
 * as far as the squad stands from the middle, kept on the map. A lone squad's middle is its
 * own, so it goes to the point itself. Other orders are the same for every squad. */
function spreadClick(click: Click, squad: SquadView, middle: Vec2, context: ToolContext): Click {
  if (click.kind !== 'point' && click.kind !== 'relocate') return click;
  if (squad.centroid.x === middle.x && squad.centroid.y === middle.y) return click;
  const width = context.mapWidth * context.cellSize;
  const height = context.mapHeight * context.cellSize;
  const x = click.to.x + squad.centroid.x - middle.x;
  const y = click.to.y + squad.centroid.y - middle.y;
  const to = { x: Math.min(Math.max(x, 0), width - 1e-3), y: Math.min(Math.max(y, 0), height - 1e-3) };
  return { ...click, to };
}

/** Whether a structure is a site still being built: fewer of its cells stand than it has. */
export function isSite(s: StructureView): boolean {
  if (s.shape.kind !== 'line') return false;
  return s.built < s.shape.last - s.shape.first + 1;
}
