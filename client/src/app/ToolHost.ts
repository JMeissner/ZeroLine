import type { Catalog, MapDef, SquadRef, Vec2 } from '../bridge/protocol';
import type { SimClient } from '../bridge/SimClient';
import { sameSquad, Side, type Snapshot } from '../bridge/snapshot';
import type { SelectionView, ToolChoice, ToolState, ViewModel } from '../state/store';
import { DemolishTool } from '../tools/DemolishTool';
import { MoveSquadTool } from '../tools/MoveSquadTool';
import type { Tool, ToolContext } from '../tools/Tool';

/** The store setters the tools' state goes to. */
export type ToolSink = Pick<ViewModel, 'setTool' | 'setSelection'>;

/** Where the selection is drawn (the renderer, or a fake in tests). */
export type SelectionTarget = { setSelection(selected: SquadRef | undefined): void };

/**
 * Holds the active tool: left clicks (already in world meters) and keys go to it, its
 * commands go to the sim, and its selection goes to the store and the battlefield.
 * Switching tools starts the new one fresh, so the selection is reset.
 */
export class ToolHost {
  private active: Tool | undefined;
  private latest: { snapshot: Snapshot; catalog: Catalog } | undefined;
  private shownSelection: SelectionView | undefined;

  constructor(
    private readonly sim: Pick<SimClient, 'send'>,
    private readonly map: MapDef,
    private readonly view: ToolSink,
    private readonly battlefield: SelectionTarget,
  ) {}

  /** Picks a tool, or puts it away if it's the active one. */
  choose(kind: ToolChoice): void {
    this.active = this.active?.kind === kind ? undefined : kind === 'move' ? new MoveSquadTool() : new DemolishTool();
    this.refresh();
  }

  pointerDown(at: Vec2): void {
    const context = this.context();
    if (!this.active || !context) return;
    const commands = this.active.onPointerDown(at, context);
    if (commands.length > 0) this.sim.send(commands);
    this.refresh();
  }

  key(key: string): void {
    this.active?.onKey(key);
    this.refresh();
  }

  /** A new snapshot: the selected squad's status may have changed. */
  update(snapshot: Snapshot, catalog: Catalog): void {
    this.latest = { snapshot, catalog };
    this.refreshSelection();
  }

  private context(): ToolContext | undefined {
    if (!this.latest) return undefined;
    const { snapshot, catalog } = this.latest;
    return {
      squads: snapshot.squads,
      destructibles: this.map.destructibles,
      destroyed: snapshot.destroyed,
      cellSize: this.map.cellSize,
      catalog,
    };
  }

  private refresh(): void {
    this.view.setTool(this.state());
    this.refreshSelection();
  }

  private state(): ToolState {
    switch (this.active?.kind) {
      case undefined:
        return { kind: 'idle' };
      case 'move':
        return { kind: 'move', selected: this.active.preview().selected };
      case 'demolish':
        return { kind: 'demolish' };
    }
  }

  private refreshSelection(): void {
    const selected = this.active?.preview().selected;
    this.battlefield.setSelection(selected);
    const next = this.describe(selected);
    const shown = this.shownSelection;
    const same =
      shown === next ||
      (shown !== undefined && next !== undefined && shown.unit === next.unit && shown.side === next.side && shown.status === next.status);
    if (same) return;
    this.shownSelection = next;
    this.view.setSelection(next);
  }

  private describe(selected: SquadRef | undefined): SelectionView | undefined {
    if (!selected || !this.latest) return undefined;
    const { snapshot, catalog } = this.latest;
    const squad = snapshot.squads.find((s) => sameSquad(s.ref, selected));
    if (!squad) return undefined;
    return {
      unit: catalog.units[squad.unit]?.name ?? `unit ${squad.unit}`,
      side: squad.side === Side.Attacker ? 'attacker' : 'defender',
      status: squad.status,
    };
  }
}
