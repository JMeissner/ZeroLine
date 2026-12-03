// Pointer and keys on the canvas → the active tool → its effects on the editor's state.
// Left button and keys go to the tool; the camera has the wheel, right and middle drag,
// WASD and Home (EditorCanvas). Shortcuts: tool letters, Ctrl+Z / Ctrl+Y, Ctrl+S.
import type { Point } from './doc/doc';
import { useEditor } from './doc/store';
import type { EditorContext, EditorTool, Effect, Modifiers } from './tools/Tool';
import { makeTool } from './tools/tools';
import { TOOL_KEYS } from './ui/Toolbar';

/** Two presses this close in time and space are a double click. */
const DOUBLE_MS = 350;
const DOUBLE_PX = 5;
const LEFT = 0;

export type ToolInput = {
  /** The tool's sketch for the overlay. */
  tool(): EditorTool;
  /** Applies effects (also those of a UI action). */
  apply(effects: readonly Effect[]): void;
};

export function attachToolInput(
  canvas: HTMLCanvasElement,
  worldAt: (screen: { x: number; y: number }) => Point,
  context: () => EditorContext | undefined,
  shortcuts: { save(): void; changed(): void },
): ToolInput {
  const editor = useEditor;
  let tool = makeTool(editor.getState().tool);
  editor.subscribe((s, before) => {
    if (s.tool !== before.tool) tool = makeTool(s.tool);
  });
  let last: { time: number; x: number; y: number } | undefined;
  let held = false;

  const apply = (effects: readonly Effect[]) => {
    const s = editor.getState();
    for (const e of effects) {
      switch (e.kind) {
        case 'edit':
          s.edit(e.doc, e.group);
          s.setStatus(e.label);
          break;
        case 'select':
          s.select(e.selection);
          break;
        case 'vertex':
          s.setVertex(e.vertex);
          break;
        case 'status':
          s.setStatus(e.text);
          break;
      }
    }
    shortcuts.changed();
  };
  const local = (event: MouseEvent) => {
    const r = canvas.getBoundingClientRect();
    return { x: event.clientX - r.left, y: event.clientY - r.top };
  };
  const modifiers = (event: MouseEvent | KeyboardEvent, clicks = 1): Modifiers => ({ alt: event.altKey, shift: event.shiftKey, ctrl: event.ctrlKey || event.metaKey, clicks });
  const run = (call: (c: EditorContext) => Effect[]) => {
    const c = context();
    if (c) apply(call(c));
  };

  canvas.addEventListener('pointerdown', (event) => {
    if (event.button !== LEFT) return;
    event.preventDefault();
    canvas.setPointerCapture?.(event.pointerId);
    const p = local(event);
    const double = last !== undefined && event.timeStamp - last.time < DOUBLE_MS && Math.hypot(p.x - last.x, p.y - last.y) < DOUBLE_PX;
    last = double ? undefined : { time: event.timeStamp, x: p.x, y: p.y };
    held = true;
    (document.activeElement as HTMLElement | null)?.blur?.();
    run((c) => tool.down(worldAt(p), c, modifiers(event, double ? 2 : 1)));
  });
  canvas.addEventListener('pointermove', (event) => {
    run((c) => tool.move(worldAt(local(event)), c, modifiers(event)));
  });
  canvas.addEventListener('pointerup', (event) => {
    if (event.button !== LEFT || !held) return;
    held = false;
    run((c) => tool.up(worldAt(local(event)), c, modifiers(event)));
  });
  canvas.addEventListener('contextmenu', (event) => event.preventDefault());

  window.addEventListener('keydown', (event) => {
    if (isTyping(event.target)) return;
    const s = editor.getState();
    const ctrl = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (ctrl && key === 's') {
      event.preventDefault();
      shortcuts.save();
      return;
    }
    if (ctrl && (key === 'y' || (key === 'z' && event.shiftKey))) {
      event.preventDefault();
      s.redo();
      shortcuts.changed();
      return;
    }
    if (ctrl && key === 'z') {
      event.preventDefault();
      s.undo();
      shortcuts.changed();
      return;
    }
    const choice = !ctrl && !event.altKey ? TOOL_KEYS[key] : undefined;
    if (choice) {
      s.setTool(choice);
      return;
    }
    if (['Delete', 'Backspace', 'Enter', 'Escape'].includes(event.key) || (ctrl && key === 'd')) {
      event.preventDefault();
      run((c) => tool.key(event.key, c, modifiers(event)));
    }
  });

  return { tool: () => tool, apply };
}

function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLInputElement) return !['range', 'checkbox'].includes(target.type);
  return target.isContentEditable || ['TEXTAREA', 'SELECT'].includes(target.tagName);
}
