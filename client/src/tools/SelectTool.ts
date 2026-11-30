import { type Command, PLAYER, type Place, type Vec2 } from '../bridge/protocol';
import { sameRef } from '../bridge/snapshot';
import { dragArea, everyCell, isDrag } from './geometry';
import { destructibleAt, nearestSquad, structureAt, zoneAt } from './hitTest';
import type { Selection, Shape, Tool, ToolContext, ToolPreview } from './Tool';

/**
 * The default tool. Click an own squad, structure or zone to select it. With a squad
 * selected: click a zone or a standing building, or drag a new zone, to send it there.
 * Delete sells back the squad or structure (in prep), or erases the zone; Escape clears.
 * A selection that leaves the picture is cleared.
 */
export class SelectTool implements Tool {
  readonly kind = 'select';
  private selection: Selection | undefined;
  private drag: { from: Vec2; to: Vec2 } | undefined;
  private shape: Shape | undefined;

  onPointerDown(at: Vec2, context: ToolContext): Command[] {
    const squad = nearestSquad(
      context.squads.filter((s) => s.side === context.player),
      at,
    );
    if (squad) {
      this.selection = { kind: 'squad', ref: squad.ref };
      return [];
    }
    if (this.selection?.kind === 'squad') {
      // A drag (or a click on a place) sends it; see `onPointerUp`.
      this.drag = { from: at, to: at };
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

  onPointerMove(at: Vec2, context: ToolContext): void {
    if (!this.drag) return;
    this.drag.to = at;
    if (!isDrag(this.drag.from, at, context.cellSize)) {
      this.shape = undefined;
      return;
    }
    const area = dragArea(this.drag.from, at, context.cellSize, context.mapWidth, context.mapHeight);
    const ok = context.phase !== 'prep' || everyCell(area, context.deployable);
    this.shape = { kind: 'zone', area, hint: ok ? 'ok' : 'blocked' };
  }

  onPointerUp(at: Vec2, context: ToolContext): Command[] {
    const drag = this.drag;
    this.drag = undefined;
    this.shape = undefined;
    const selected = this.selection;
    if (!drag || selected?.kind !== 'squad') return [];
    const to = this.place(drag.from, at, context);
    if (!to) {
      this.selection = undefined;
      return [];
    }
    return [{ player: PLAYER, order: { kind: 'send', squad: selected.ref, to } }];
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
    if (!list.some((x) => sameRef(x.ref, s.ref))) this.selection = undefined;
  }

  preview(): ToolPreview {
    return { selection: this.selection, shape: this.shape };
  }

  private place(from: Vec2, to: Vec2, context: ToolContext): Place | undefined {
    const { cellSize } = context;
    if (isDrag(from, to, cellSize)) {
      return { kind: 'newZone', area: dragArea(from, to, cellSize, context.mapWidth, context.mapHeight) };
    }
    const building = destructibleAt(context.destructibles, cellSize, to);
    if (building !== undefined && context.destructibles[building]?.kind === 'building' && !context.destroyed[building]) {
      return { kind: 'building', building };
    }
    const zone = zoneAt(context.zones, cellSize, to);
    return zone && { kind: 'zone', zone: zone.ref };
  }
}
