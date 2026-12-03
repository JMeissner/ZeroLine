// What the editor's UI can ask for. The UI never edits the document itself: it sends these,
// and `editor/start.ts` applies them (as the game's UI sends Commands).
import type { Edges, MapSource } from '../../bridge/mapSource';
import type { MissionSetup } from '../../bridge/protocol';
import type { Feature, FeatureKey, ListName, Point } from '../doc/doc';
import type { Dialog, MissionToolChoice, Mode, Overlay, ToolChoice, View } from '../doc/store';
import type { Template } from '../doc/templates';

export type NewMap = { file: string; title: string; width: number; height: number; elevation: number };

export type MissionActions = {
  onMode(mode: Mode): void;
  onMissionTool(tool: MissionToolChoice): void;
  onOpenMission(id: string): void;
  onNewMission(): void;
  onDuplicateMission(id: string): void;
  onDeleteMission(id: string): void;
  onSaveMission(): void;
  /** Replaces the mission with an edited copy (the mission form). */
  onMissionChange(doc: MissionSetup, label: string): void;
  onReloadMission(): void;
  onKeepMineMission(): void;
  onRestoreMission(): void;
  onDiscardMission(): void;
  /** Saves the mission and the map, and plays the mission once the map is built. */
  onTestPlayMission(): void;
};

export type EditorActions = MissionActions & {
  onOpen(name: string): void;
  onNew(map: NewMap): void;
  onSave(): void;
  /** A copy of the open map (with its unsaved edits) called `to`, opened. */
  onSaveAs(to: string, missions: boolean): void;
  onDuplicate(from: string, to: string, missions: boolean): void;
  onRename(from: string, to: string): void;
  onDeleteMap(name: string): void;
  /** Takes the file on disk over the unsaved edits. */
  onReload(): void;
  /** Keeps the unsaved edits; the next save replaces the file on disk. */
  onKeepMine(): void;
  onUndo(): void;
  onRedo(): void;
  onTool(tool: ToolChoice): void;
  onView(view: View): void;
  onOverlay(overlay: Overlay): void;
  onHidden(list: ListName): void;
  onLocked(list: ListName): void;
  onSelect(selection: FeatureKey[]): void;
  /** Shows a feature or a spot. */
  onLook(target: { key: FeatureKey } | { at: Point }): void;
  /** Replaces a feature with an edited copy (the inspector). */
  onChange(key: FeatureKey, feature: Feature): void;
  /** Changes the map's own fields (name, elevation). */
  onMap(fields: Partial<Pick<MapSource, 'name' | 'elevation'>>): void;
  onReorder(key: FeatureKey, by: number): void;
  onMerge(): void;
  onDelete(): void;
  onTestPlay(): void;
  onDialog(dialog: Dialog): void;
  onAddTemplate(file: File): void;
  onTemplate(id: string, change: (t: Template) => Template): void;
  onSelectTemplate(id: string | undefined): void;
  onRemoveTemplate(id: string): void;
  /** The template tool's two-point step: two clicks, then the true distance. */
  onTwoPointScale(): void;
  /** The unsaved edits a closed tab left behind: apply them, or forget them. */
  onRestore(): void;
  onDiscard(): void;
  onResize(edges: Edges): void;
};
