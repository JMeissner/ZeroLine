// What the editor's UI can ask for. The UI never edits the document itself: it sends these,
// and `editor/start.ts` applies them (as the game's UI sends Commands).
import type { MapSource } from '../../bridge/mapSource';
import type { Feature, FeatureKey, ListName, Point } from '../doc/doc';
import type { Overlay, ToolChoice, View } from '../doc/store';

export type NewMap = { file: string; title: string; width: number; height: number; elevation: number };

export type EditorActions = {
  onOpen(name: string): void;
  onNew(map: NewMap): void;
  onSave(): void;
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
  onDialog(dialog: 'none' | 'new'): void;
};
