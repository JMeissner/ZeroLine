import { type Command, PLAYER, type Place, type Vec2 } from '../bridge/protocol';
import { sameRef } from '../bridge/snapshot';
import { cellOf, dragArea, everyCell, isDrag } from './geometry';
import { destructibleAt, nearestSquad, structureAt, zoneAt } from './hitTest';
import type { Modifiers, OrderKind, Selection, Shape, Tool, ToolContext, ToolPreview } from './Tool';

/** What a click with a squad selected does there. */
type Click =
  | { kind: 'send'; to: Place }
  | { kind: 'wire'; bridge: number }
  | { kind: 'point'; order: 'advance' | 'assault'; to: Vec2 };

/**
 * The default tool. Click an own squad, structure or zone to select it. With a squad
 * selected (plan M10, Decision 10): click a zone (prep only: the context holds no zones in
 * the battle) or a standing building, or drag a new zone, to send it there; engineers: click a standing bridge to wire it; click open ground
 * to advance there, Shift-click to assault. While a squad is selected an arrow runs from it
 * to the pointer (`blocked` outside the deployment area in prep). The squad panel's
 * Assault arms the next click to assault without Shift (`setNext`); it's back to advancing
 * after that order, or a new selection. Delete sells back the squad or structure (in prep),
 * or erases the zone; Escape clears. A selection that leaves the picture is cleared.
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

  onPointerDown(at: Vec2, context: ToolContext, modifiers: Modifiers = { shift: false }): Command[] {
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
      case 'point':
        this.next = 'advance';
        return [{ player: PLAYER, order: { kind: click.order, squad, to: click.to } }];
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
    const order: OrderKind = click.kind === 'point' ? click.order : click.kind === 'wire' ? 'wire' : 'send';
    const cell = cellOf(at, context.cellSize);
    const blocked = click.kind === 'point' && context.phase === 'prep' && !context.deployable(cell.x, cell.y);
    return { kind: 'order', from: squad.centroid, to: at, order, bridge: click.kind === 'wire' ? click.bridge : undefined, hint: blocked ? 'blocked' : 'ok' };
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
    const zone = zoneAt(context.zones, cellSize, to);
    if (zone) return { kind: 'send', to: { kind: 'zone', zone: zone.ref } };
    return { kind: 'point', order: shift || this.next === 'assault' ? 'assault' : 'advance', to: { x: to.x, y: to.y } };
  }
}
