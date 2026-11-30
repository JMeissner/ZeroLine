import { decodeSectors } from '../bridge/mapGrid';
import type { Catalog, Command, MapDef, Vec2 } from '../bridge/protocol';
import { sameRef, Side, type Snapshot } from '../bridge/snapshot';
import type { Marks } from '../render/Layer';
import type { SelectionView, ToolChoice, ToolState, ViewModel } from '../state/store';
import { BuildTool } from '../tools/BuildTool';
import { DemolishTool } from '../tools/DemolishTool';
import { DeployTool } from '../tools/DeployTool';
import { MoveSquadTool } from '../tools/MoveSquadTool';
import { SelectTool } from '../tools/SelectTool';
import type { Modifiers, Tool, ToolContext, ToolPreview } from '../tools/Tool';

/** The store setters the tools' state goes to. */
export type ToolSink = Pick<ViewModel, 'setTool' | 'setSelection'>;

/** Where the selection and the tool's shape are drawn (the renderer, or a fake in tests). */
export type MarksTarget = { setMarks(marks: Marks): void };

/**
 * Holds the active tool (the select tool when nothing else is picked): pointer input
 * (already in world meters) and keys go to it, its commands go to the sim, its state and
 * selection go to the store, and its selection and shape go to the battlefield. Picking a
 * tool starts it fresh; picking the active one again, or Escape from a palette tool, goes
 * back to selecting.
 */
export class ToolHost {
  private active: Tool = new SelectTool();
  private latest: { snapshot: Snapshot; catalog: Catalog } | undefined;
  /** Per map cell: 1 where the player may deploy and build. Built with the catalog. */
  private deployable: Uint8Array | undefined;
  private shownSelection: SelectionView | undefined;
  private shownTool: ToolState | undefined;

  constructor(
    private readonly sim: { send(commands: Command[]): void },
    private readonly map: MapDef,
    private readonly view: ToolSink,
    private readonly battlefield: MarksTarget,
  ) {
    this.refresh();
  }

  choose(choice: ToolChoice): void {
    this.active = sameChoice(this.active, choice) ? new SelectTool() : makeTool(choice);
    this.refresh();
  }

  pointerDown(at: Vec2, modifiers: Modifiers = { shift: false }): void {
    const context = this.context();
    if (context) this.send(this.active.onPointerDown(at, context, modifiers));
  }

  pointerMove(at: Vec2): void {
    const context = this.context();
    if (!context) return;
    this.active.onPointerMove(at, context);
    this.refresh();
  }

  pointerUp(at: Vec2): void {
    const context = this.context();
    if (context) this.send(this.active.onPointerUp(at, context));
  }

  key(key: string): void {
    const context = this.context();
    if (!context) return;
    this.send(this.active.onKey(key, context));
    if (key === 'Escape' && (this.active.kind === 'deploy' || this.active.kind === 'build')) {
      this.active = new SelectTool();
      this.refresh();
    }
  }

  /** A new snapshot: a selection may be gone, the budget changed. */
  update(snapshot: Snapshot, catalog: Catalog): void {
    if (!this.deployable) this.deployable = deployMask(this.map, catalog);
    this.latest = { snapshot, catalog };
    const context = this.context();
    if (context) this.active.update(context);
    this.refresh();
  }

  private send(commands: Command[]): void {
    if (commands.length > 0) this.sim.send(commands);
    this.refresh();
  }

  private context(): ToolContext | undefined {
    if (!this.latest) return undefined;
    const { snapshot, catalog } = this.latest;
    const mask = this.deployable;
    const width = this.map.width;
    return {
      squads: snapshot.squads,
      zones: snapshot.zones,
      structures: snapshot.structures,
      destructibles: this.map.destructibles,
      destroyed: snapshot.destroyed,
      cellSize: this.map.cellSize,
      mapWidth: this.map.width,
      mapHeight: this.map.height,
      catalog,
      player: catalog.mission.player === 'attacker' ? Side.Attacker : Side.Defender,
      phase: snapshot.phase,
      budget: snapshot.budget,
      deployable: (x, y) => x >= 0 && x < width && y >= 0 && y < this.map.height && mask?.[y * width + x] === 1,
    };
  }

  private refresh(): void {
    const state = toolState(this.active);
    if (!sameTool(state, this.shownTool)) {
      this.shownTool = state;
      this.view.setTool(state);
    }
    const preview = this.active.preview();
    this.battlefield.setMarks(marks(preview));
    const next = this.describe(preview);
    if (!sameSelection(next, this.shownSelection)) {
      this.shownSelection = next;
      this.view.setSelection(next);
    }
  }

  private describe({ selection }: ToolPreview): SelectionView | undefined {
    if (!selection || !this.latest) return undefined;
    const { snapshot, catalog } = this.latest;
    switch (selection.kind) {
      case 'zone': {
        const zone = snapshot.zones.find((z) => sameRef(z.ref, selection.ref));
        return zone && { kind: 'zone', squads: zone.squads };
      }
      case 'structure': {
        const s = snapshot.structures.find((x) => sameRef(x.ref, selection.ref));
        return s && { kind: 'structure', name: catalog.structures[s.def]?.name ?? 'Structure' };
      }
      case 'squad': {
        const squad = snapshot.squads.find((s) => sameRef(s.ref, selection.ref));
        if (!squad) return undefined;
        const unit = catalog.units[squad.unit];
        return {
          kind: 'squad',
          unit: unit?.name ?? `unit ${squad.unit}`,
          side: squad.side === Side.Attacker ? 'attacker' : 'defender',
          status: squad.status,
          alive: squad.alive,
          size: unit?.squadSize ?? squad.alive,
          own: snapshot.viewer === 'all' || snapshot.viewer === squad.side,
          // Hundredths: the panel shows two decimals, and the store changes only when they do.
          morale: Math.round(squad.morale * 100) / 100,
          suppression: Math.round(squad.suppression * 100) / 100,
        };
      }
    }
  }
}

function makeTool(choice: ToolChoice): Tool {
  switch (choice.kind) {
    case 'deploy':
      return new DeployTool(choice.unit);
    case 'build':
      return new BuildTool(choice.structure);
    case 'move':
      return new MoveSquadTool();
    case 'demolish':
      return new DemolishTool();
  }
}

function sameChoice(tool: Tool, choice: ToolChoice): boolean {
  if (tool instanceof DeployTool) return choice.kind === 'deploy' && choice.unit === tool.unit;
  if (tool instanceof BuildTool) return choice.kind === 'build' && choice.structure === tool.structure;
  return tool.kind === choice.kind;
}

function toolState(tool: Tool): ToolState {
  if (tool instanceof DeployTool) return { kind: 'deploy', unit: tool.unit };
  if (tool instanceof BuildTool) return { kind: 'build', structure: tool.structure, turned: tool.isTurned() };
  if (tool instanceof MoveSquadTool) {
    const s = tool.preview().selection;
    return { kind: 'move', selected: s?.kind === 'squad' ? s.ref : undefined };
  }
  return tool instanceof DemolishTool ? { kind: 'demolish' } : { kind: 'select' };
}

function marks({ selection, shape }: ToolPreview): Marks {
  return {
    squad: selection?.kind === 'squad' ? selection.ref : undefined,
    zone: selection?.kind === 'zone' ? selection.ref : undefined,
    structure: selection?.kind === 'structure' ? selection.ref : undefined,
    shape: shape && { kind: shape.kind, area: shape.area, blocked: shape.hint === 'blocked' },
  };
}

/** Per map cell: 1 inside the mission's deployment sectors. */
export function deployMask(map: MapDef, catalog: Catalog): Uint8Array {
  const sectors = decodeSectors(map);
  const deploy = new Set(catalog.mission.deploy);
  return Uint8Array.from(sectors.cells, (s) => (deploy.has(s) ? 1 : 0));
}

function sameTool(a: ToolState, b: ToolState | undefined): boolean {
  if (!b) return false;
  switch (a.kind) {
    case 'move':
      return b.kind === 'move' && (a.selected === b.selected || sameRef(a.selected, b.selected));
    case 'deploy':
      return b.kind === 'deploy' && a.unit === b.unit;
    case 'build':
      return b.kind === 'build' && a.structure === b.structure && a.turned === b.turned;
    case 'select':
    case 'demolish':
      return a.kind === b.kind;
  }
}

function sameSelection(a: SelectionView | undefined, b: SelectionView | undefined): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return JSON.stringify(a) === JSON.stringify(b);
}
