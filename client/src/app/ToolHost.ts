import { decodeSectors, type Grid } from '../bridge/mapGrid';
import { type Catalog, type Command, type MapDef, PLAYER, type SquadRef, type Vec2 } from '../bridge/protocol';
import { sameRef, Side, type Snapshot, zonesShown } from '../bridge/snapshot';
import type { Marks, MarkShape } from '../render/Layer';
import { symbolStacks, symbolsOn } from '../render/symbols';
import type { BuildOption, SelectionView, ToolChoice, ToolState, ViewModel } from '../state/store';
import { BuildTool } from '../tools/BuildTool';
import { DemolishTool } from '../tools/DemolishTool';
import { DeployTool } from '../tools/DeployTool';
import { SelectTool } from '../tools/SelectTool';
import { TargetAbilityTool } from '../tools/TargetAbilityTool';
import type { Modifiers, Shape, Tool, ToolContext, ToolPreview } from '../tools/Tool';
import { isBase } from './recruitViews';
import { sectorAt } from './strikeText';
import { SquadNames } from './squadNames';

/** The store setters the tools' state goes to. */
export type ToolSink = Pick<ViewModel, 'setTool' | 'setSelection' | 'setRecruitPanel'>;

/** Where the selection and the tool's shape are drawn (the renderer, or a fake in tests),
 * and its zoom (px per m; the map symbols depend on it). */
export type MarksTarget = { setMarks(marks: Marks): void; zoom(): number | undefined };

/** The tools Escape and a right click put away (a right click orders with the select tool). */
const PUT_AWAY = new Set(['deploy', 'recruit', 'build', 'construct', 'ability']);
/** The tools only prep has. */
const PREP_TOOLS = new Set(['deploy', 'build']);

/**
 * Holds the active tool (the select tool when nothing else is picked): pointer input
 * (already in world meters) and keys go to it, its commands go to the sim, its state and
 * selection go to the store, and its selection and shape go to the battlefield. Picking a
 * tool starts it fresh; picking the active one again, or Escape from a palette or ability
 * tool, goes back to selecting. In the assault, `1`–`9` pick the player's abilities in the
 * mission's order; after a cast the ability tool goes back to selecting, so a second
 * barrage is a deliberate choice. The right button orders the selected squads; with a
 * palette or ability tool, or with Assault armed, a right click cancels that instead and
 * the squads stay selected. An airlift flies the squad that was selected; Escape goes back to
 * picking another first. The squad panel's orders come here too: Hold, and arming the
 * next left click to assault. A click on the command post in the assault unfolds the Recruit
 * panel (plan M24). The player's squads are numbered per unit (`squadNames.ts`)
 * for the panel.
 */
export class ToolHost {
  private active: Tool = new SelectTool();
  private latest: { snapshot: Snapshot; catalog: Catalog } | undefined;
  /** Per map cell: 1 where the player may deploy and build. Built with the catalog. */
  private deployable: Uint8Array | undefined;
  private shownSelection: SelectionView | undefined;
  private shownTool: ToolState | undefined;
  private names = new SquadNames();
  private readonly sectors: Grid<number>;

  constructor(
    private readonly sim: { send(commands: Command[]): void },
    private readonly map: MapDef,
    private readonly view: ToolSink,
    private readonly battlefield: MarksTarget,
  ) {
    this.sectors = decodeSectors(map);
    this.refresh();
  }

  choose(choice: ToolChoice): void {
    if (choice.kind === 'construct') {
      this.construct(choice.structure);
      return;
    }
    this.active = sameChoice(this.active, choice) ? new SelectTool() : makeTool(choice, this.selectedSquad());
    this.refresh();
  }

  /** The one squad selected, if there is one: an airlift takes it. */
  private selectedSquad(): SquadRef | undefined {
    const squads = this.active instanceof SelectTool ? this.active.selectedSquads() : [];
    return squads.length === 1 ? squads[0] : undefined;
  }

  /** Lays a line of `structure` out for the selected engineers; again puts it away, with
   * them still selected. */
  private construct(structure: number): void {
    const tool = this.active;
    if (tool instanceof BuildTool && tool.by.kind === 'engineers') {
      this.backTo(tool.by.squad);
      return;
    }
    const squads = tool instanceof SelectTool ? tool.selectedSquads() : [];
    const squad = squads.length === 1 ? squads[0] : undefined;
    if (!squad) return;
    this.active = new BuildTool(structure, { kind: 'engineers', squad });
    this.refresh();
  }

  /** Back to selecting, with `squad` selected. */
  private backTo(squad: SquadRef): void {
    const select = new SelectTool();
    select.selectSquad(squad);
    this.active = select;
    this.refresh();
  }

  pointerDown(at: Vec2, modifiers: Modifiers = { shift: false }): void {
    const context = this.context();
    if (context) this.send(this.active.onPointerDown(at, context, modifiers));
  }

  pointerMove(at: Vec2, modifiers: Modifiers = { shift: false }): void {
    const context = this.context();
    if (!context) return;
    this.active.onPointerMove(at, context, modifiers);
    this.refresh();
  }

  /** A new battle: back to selecting, nothing selected, the deployment area unknown, the
   * squads numbered from 1 again. */
  reset(): void {
    this.active = new SelectTool();
    this.latest = undefined;
    this.deployable = undefined;
    this.names = new SquadNames();
    this.refresh();
  }

  /** Hold (the squad panel, H): the selected own squads halt where they stand; the sim has
   * no hold order, so each advances to its own centroid. */
  hold(): void {
    const selected = this.active instanceof SelectTool ? this.active.selectedSquads() : [];
    const context = this.context();
    if (selected.length === 0 || !context) return;
    const squads = context.squads.filter((s) => s.side === context.player && selected.some((r) => sameRef(r, s.ref)));
    this.send(squads.map((squad) => ({ player: PLAYER, order: { kind: 'advance', squad: squad.ref, to: { ...squad.centroid } } })));
  }

  /** Advance or Assault (the squad panel): Assault arms the next left click to assault. */
  arm(order: 'advance' | 'assault'): void {
    if (!(this.active instanceof SelectTool)) return;
    this.active.setNext(order);
    this.refresh();
  }

  pointerUp(at: Vec2): void {
    const context = this.context();
    if (!context) return;
    this.send(this.active.onPointerUp(at, context));
    if (this.active instanceof SelectTool && context.phase === 'assault' && this.baseSelected(context)) this.view.setRecruitPanel('shown');
  }

  /** Whether what's selected is a base squads come from. */
  private baseSelected(context: ToolContext): boolean {
    const selection = this.active.preview().selection;
    if (selection?.kind !== 'structure') return false;
    const s = context.structures.find((x) => sameRef(x.ref, selection.ref));
    return s !== undefined && isBase(s.def, context.catalog);
  }

  key(key: string): void {
    const context = this.context();
    if (!context) return;
    const hotkey = /^[1-9]$/.test(key) ? Number(key) : undefined;
    if (hotkey !== undefined) {
      const ability = this.abilityUses()[hotkey - 1];
      if (context.phase === 'assault' && ability !== undefined) this.choose({ kind: 'ability', ability });
      return;
    }
    if (key === 'Escape' && this.active instanceof TargetAbilityTool && this.active.back(context)) {
      this.refresh();
      return;
    }
    this.send(this.active.onKey(key, context));
    if (key === 'Escape' && PUT_AWAY.has(this.active.kind)) this.putAway();
  }

  /** A right press with Ctrl: the select tool starts a zone for the selected squads (a
   * right drag without Ctrl is the camera's). */
  orderDown(at: Vec2, modifiers: Modifiers): void {
    const context = this.context();
    if (!context || !(this.active instanceof SelectTool)) return;
    this.active.orderDown(at, context, modifiers);
    this.refresh();
  }

  /** A right click (or the end of a Ctrl drag) at `at`: puts a palette or ability tool away,
   * or disarms Assault, keeping the squads selected; otherwise orders the selected squads. */
  rightClick(at: Vec2, modifiers: Modifiers = { shift: false }): void {
    const tool = this.active;
    if (tool instanceof BuildTool && tool.by.kind === 'engineers') {
      this.backTo(tool.by.squad);
      return;
    }
    if (PUT_AWAY.has(tool.kind)) {
      this.putAway();
      return;
    }
    if (!(tool instanceof SelectTool)) return;
    if (tool.nextOrder() === 'assault') {
      tool.setNext('advance');
      this.refresh();
      return;
    }
    const context = this.context();
    if (context) this.send(tool.order(at, context, modifiers));
  }

  /** Back to selecting, with nothing selected (a new tutorial card). */
  putAway(): void {
    this.active = new SelectTool();
    this.refresh();
  }

  /** The player's abilities, in the mission's order. */
  private abilityUses(): readonly number[] {
    const mission = this.latest?.catalog.mission;
    if (!mission) return [];
    return mission.abilities[mission.player].use;
  }

  /** A new snapshot: a selection may be gone, the budget changed. Once prep is over, a
   * deploy or build tool is put away. */
  update(snapshot: Snapshot, catalog: Catalog): void {
    if (!this.deployable) this.deployable = deployMask(this.map, catalog);
    this.latest = { snapshot, catalog };
    this.names.update(snapshot.squads, catalog.mission.player === 'attacker' ? Side.Attacker : Side.Defender);
    const over = (snapshot.phase !== 'prep' && PREP_TOOLS.has(this.active.kind)) || (snapshot.phase !== 'assault' && this.active.kind === 'recruit');
    if (over) this.active = new SelectTool();
    const context = this.context();
    if (context) this.active.update(context);
    this.refresh();
  }

  private send(commands: Command[]): void {
    if (commands.length > 0) this.sim.send(commands);
    if (commands.length > 0 && this.active.kind === 'ability') this.active = new SelectTool();
    // A line laid out: the engineers stay selected, to lay out the next.
    const tool = this.active;
    if (commands.length > 0 && tool instanceof BuildTool && tool.by.kind === 'engineers') {
      this.backTo(tool.by.squad);
      return;
    }
    this.refresh();
  }

  private context(): ToolContext | undefined {
    if (!this.latest) return undefined;
    const { snapshot, catalog } = this.latest;
    const mask = this.deployable;
    const width = this.map.width;
    const player = catalog.mission.player === 'attacker' ? Side.Attacker : Side.Defender;
    return {
      squads: snapshot.squads,
      zones: zonesShown(snapshot),
      structures: snapshot.structures,
      destructibles: this.map.destructibles,
      destroyed: snapshot.destroyed,
      cellSize: this.map.cellSize,
      mapWidth: this.map.width,
      mapHeight: this.map.height,
      catalog,
      player,
      phase: snapshot.phase,
      supplies: snapshot.supplies.left,
      deployable: (x, y) => x >= 0 && x < width && y >= 0 && y < this.map.height && mask?.[y * width + x] === 1,
      abilities: snapshot.abilities,
      symbols: this.symbols(snapshot, player),
    };
  }

  /** The player's map symbols as the battlefield draws them now, their boxes in meters. */
  private symbols(snapshot: Snapshot, player: Side): ToolContext['symbols'] {
    const zoom = this.battlefield.zoom();
    if (zoom === undefined || !symbolsOn(zoom)) return [];
    return symbolStacks(snapshot.squads, zoom, snapshot.viewer)
      .filter((stack) => stack.own)
      .flatMap((stack) =>
        stack.entries
          .filter((e) => e.side === player)
          .map((e) => ({
            box: { x: stack.anchor.x + e.box.dx / zoom, y: stack.anchor.y + e.box.dy / zoom, width: e.box.width / zoom, height: e.box.height / zoom },
            squads: e.squads,
          })),
      );
  }

  private refresh(): void {
    const state = toolState(this.active, this.map.cellSize, this.latest && this.context());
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
    const next = this.active instanceof SelectTool ? this.active.nextOrder() : 'advance';
    switch (selection.kind) {
      case 'zone': {
        const zone = snapshot.zones.find((z) => sameRef(z.ref, selection.ref));
        return zone && { kind: 'zone', squads: zone.squads };
      }
      case 'structure': {
        const s = snapshot.structures.find((x) => sameRef(x.ref, selection.ref));
        return s && { kind: 'structure', name: catalog.structures[s.def]?.name ?? 'Structure' };
      }
      case 'squads': {
        const squads = snapshot.squads.filter((s) => selection.refs.some((r) => sameRef(r, s.ref)));
        if (squads.length > 1) {
          const moves = squads.some((s) => catalog.units[s.unit]?.mobility.kind !== 'emplaced');
          return { kind: 'group', count: squads.length, moves, next };
        }
        const squad = squads[0];
        if (!squad) return undefined;
        const unit = catalog.units[squad.unit];
        const unitName = unit?.name ?? `unit ${squad.unit}`;
        const sector = sectorAt(this.sectors, this.map.cellSize, squad.centroid);
        const own = snapshot.viewer === 'all' || snapshot.viewer === squad.side;
        return {
          kind: 'squad',
          unit: unitName,
          unitId: unit?.id ?? '',
          name: this.names.name(squad.ref, unitName),
          sector: sector === undefined ? undefined : this.map.sectors[sector]?.name,
          next,
          moves: unit?.mobility.kind !== 'emplaced',
          side: squad.side === Side.Attacker ? 'attacker' : 'defender',
          status: squad.status,
          alive: squad.alive,
          size: unit?.squadSize ?? squad.alive,
          own,
          // Hundredths: the panel shows two decimals, and the store changes only when they do.
          morale: Math.round(squad.morale * 100) / 100,
          suppression: Math.round(squad.suppression * 100) / 100,
          builds: own && snapshot.phase === 'assault' && unit?.builds ? buildOptions(catalog, squad.alive) : [],
        };
      }
    }
  }
}

/** What a squad of engineers with `alive` soldiers can build in the assault: the mission's
 * line structures that can be built then, and how long the squad takes per cell. */
function buildOptions(catalog: Catalog, alive: number): BuildOption[] {
  return catalog.mission.structures.flatMap((i): BuildOption[] => {
    const def = catalog.structures[i];
    if (!def || def.work === undefined) return [];
    const perSoldier = def.work / Math.max(alive, 1);
    if (def.shape.kind === 'line') return [{ structure: i, name: def.name, seconds: perSoldier, per: 'cell' }];
    const cells = def.shape.width * def.shape.height;
    return [{ structure: i, name: def.name, seconds: perSoldier * cells, per: 'piece' }];
  });
}

/** The tool for `choice`; an airlift starts with `squad` picked. */
function makeTool(choice: ToolChoice, squad: SquadRef | undefined): Tool {
  switch (choice.kind) {
    case 'deploy':
    case 'recruit':
      return new DeployTool(choice.unit, choice.kind);
    case 'build':
      return new BuildTool(choice.structure);
    case 'construct':
      return new SelectTool();
    case 'demolish':
      return new DemolishTool();
    case 'ability':
      return new TargetAbilityTool(choice.ability, squad);
  }
}

function sameChoice(tool: Tool, choice: ToolChoice): boolean {
  if (tool instanceof DeployTool) return choice.kind === tool.kind && choice.unit === tool.unit;
  if (tool instanceof BuildTool) return (choice.kind === 'build' || choice.kind === 'construct') && choice.kind === tool.kind && choice.structure === tool.structure;
  if (tool instanceof TargetAbilityTool) return choice.kind === 'ability' && choice.ability === tool.ability;
  return tool.kind === choice.kind;
}

/** The active tool for the store; a line being dragged measured in meters (`cellSize`). */
function toolState(tool: Tool, cellSize: number, context: ToolContext | undefined): ToolState {
  if (tool instanceof DeployTool) return { kind: tool.kind, unit: tool.unit };
  if (tool instanceof BuildTool && tool.by.kind === 'engineers') return { kind: 'construct', structure: tool.structure };
  if (tool instanceof BuildTool) {
    const line = tool.line();
    return { kind: 'build', structure: tool.structure, turned: tool.isTurned(), line: line && { meters: line.cells * cellSize, cost: line.cost } };
  }
  if (tool instanceof TargetAbilityTool) return { kind: 'ability', ability: tool.ability, step: context && tool.step(context) };
  return tool instanceof DemolishTool ? { kind: 'demolish' } : { kind: 'select' };
}

function marks({ selection, shape, aim, placing }: ToolPreview): Marks {
  return {
    squads: selection?.kind === 'squads' ? selection.refs : [],
    zone: selection?.kind === 'zone' ? selection.ref : undefined,
    structure: selection?.kind === 'structure' ? selection.ref : undefined,
    shape: shape && markShape(shape),
    aim,
    placing,
  };
}

function markShape(shape: Shape): MarkShape {
  if (shape.kind === 'window') return { kind: 'window', from: shape.from, to: shape.to };
  const blocked = shape.hint === 'blocked';
  switch (shape.kind) {
    case 'zone':
    case 'footprint':
      return { kind: shape.kind, area: shape.area, blocked };
    case 'line':
      return { kind: 'line', from: shape.from, to: shape.to, blocked };
    case 'circle':
      return { kind: 'circle', center: shape.center, radius: shape.radius, blocked };
    case 'corridor':
      return { kind: 'corridor', from: shape.from, to: shape.to, width: shape.width, blocked };
    case 'arc':
      return { kind: 'arc', center: shape.center, toward: shape.toward, arc: shape.arc, range: shape.range, blocked };
    case 'order':
      return { kind: 'order', from: shape.from, to: shape.to, order: shape.order, bridge: shape.bridge, zone: shape.zone, blocked };
  }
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
    case 'deploy':
      return b.kind === 'deploy' && a.unit === b.unit;
    case 'recruit':
      return b.kind === 'recruit' && a.unit === b.unit;
    case 'build':
      return b.kind === 'build' && a.structure === b.structure && a.turned === b.turned && a.line?.meters === b.line?.meters && a.line?.cost === b.line?.cost;
    case 'construct':
      return b.kind === 'construct' && a.structure === b.structure;
    case 'ability':
      return b.kind === 'ability' && a.ability === b.ability && a.step === b.step;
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
