// The help panel's text (? or the Help button), written by hand: every tool and its key,
// the modifiers, the camera and the file shortcuts. A test keeps it in step with TOOL_KEYS.
import type { ToolChoice } from '../doc/store';

/** One line per tool, by its kind. */
export const TOOL_HELP: Record<ToolChoice['kind'], string> = {
  select: 'Pick, move and reshape. Drag on empty ground to box-select.',
  road: 'Draw a road: click points, Enter to finish. Across water it gets a bridge.',
  area: 'Draw an area of the chosen kind: forest, water, field…',
  hill: 'Draw a hill’s outline; set its height in the Inspector.',
  line: 'Draw a river, stream or hedgerow with a width.',
  building: 'Drag a building on the grid, or click for a house.',
  bridge: 'Drag a bridge by hand, or click a road over water for the one the compiler would build.',
  point: 'Place an entry, a rally point, a staging point or an air entry (at the edge, where planes fly in).',
  split: 'Cut a sector in two along a line.',
  approach: 'Draw the way the enemy is expected to take from an entry.',
  label: 'Place a name on the map.',
  measure: 'Drag to measure, with the weapons’ ranges as rings.',
  template: 'Move a tracing image, or drag a corner to scale it.',
  sight: 'Hold on a point to see what an eye there sees.',
};

export const MODIFIERS: readonly [string, string][] = [
  ['Shift', 'add to the selection; keep a frame’s aspect; snap a turn to 15°'],
  ['Alt', 'a sharp corner while drawing; box-select what the box touches; scale about the middle'],
  ['Ctrl+D', 'duplicate the selection'],
  ['Ctrl+C / Ctrl+V', 'copy, and paste at the pointer (also into another map)'],
  ['Delete', 'remove the picked point or the selection'],
  ['Esc', 'drop what the tool is doing; again, back to Select (in Select: drop the selection)'],
];

export const CAMERA: readonly [string, string][] = [
  ['Wheel', 'zoom at the pointer'],
  ['Right or middle drag, W A S D', 'pan'],
  ['Home', 'fit the map'],
];

export const FILES: readonly [string, string][] = [
  ['Ctrl+S', 'save'],
  ['Ctrl+Shift+S', 'save as a new map'],
  ['Ctrl+Z / Ctrl+Y', 'undo, redo'],
  ['?', 'this help'],
];
