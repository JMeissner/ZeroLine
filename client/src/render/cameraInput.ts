// Pointer, wheel and keyboard → camera moves. Left-click stays free for the tools (M6):
// pan is right- or middle-drag and WASD/arrows, zoom is the wheel, Home fits the map. A
// right drag with Ctrl is the select tool's (a zone for the selected squads), and a right
// *click* its order: the app tells a click from a pan.
import type { Point } from './camera';

/** What the input moves. The renderer implements it with the pure camera functions. */
export interface CameraTarget {
  zoomAt(screen: Point, factor: number): void;
  panBy(screenDelta: Point): void;
  fit(): void;
}

export type CameraInput = {
  /** Applies keyboard panning for a frame that took `dtMs`. */
  update(dtMs: number): void;
  /** Listens or not (off on menus, where S and Q are menu keys). */
  set(state: 'on' | 'off'): void;
  detach(): void;
};

/** Zoom per wheel pixel: `factor = exp(−deltaY · k)`, so mouse wheels and trackpads both work. */
const WHEEL_ZOOM_PER_PX = 0.0015;
const WHEEL_LINE_PX = 16;
const WHEEL_PAGE_PX = 800;
/** Keyboard panning speed, in screen px per second. */
const KEY_PAN_PX_PER_SECOND = 700;
const MIDDLE = 1;
const RIGHT = 2;

/** The direction each pan key moves the view, by `KeyboardEvent.code` (layout-independent). */
const PAN_KEYS: Record<string, Point> = {
  KeyW: { x: 0, y: -1 },
  KeyA: { x: -1, y: 0 },
  KeyS: { x: 0, y: 1 },
  KeyD: { x: 1, y: 0 },
  ArrowUp: { x: 0, y: -1 },
  ArrowLeft: { x: -1, y: 0 },
  ArrowDown: { x: 0, y: 1 },
  ArrowRight: { x: 1, y: 0 },
};

/** Listens on `element` (the canvas) for pointer and wheel input, and on `keys` (the window)
 * for the keyboard. */
export function attachCameraInput(element: HTMLElement, keys: Window, target: CameraTarget): CameraInput {
  const held = new Set<string>();
  let drag: { pointerId: number; last: Point } | undefined;
  let state: 'on' | 'off' = 'on';

  const local = (event: MouseEvent): Point => {
    const rect = element.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  };

  const onWheel = (event: WheelEvent) => {
    event.preventDefault();
    if (state === 'off') return;
    const unit = event.deltaMode === 1 ? WHEEL_LINE_PX : event.deltaMode === 2 ? WHEEL_PAGE_PX : 1;
    target.zoomAt(local(event), Math.exp(-event.deltaY * unit * WHEEL_ZOOM_PER_PX));
  };
  const onPointerDown = (event: PointerEvent) => {
    if (state === 'off' || (event.button !== MIDDLE && event.button !== RIGHT)) return;
    if (event.button === RIGHT && event.ctrlKey) return;
    event.preventDefault();
    drag = { pointerId: event.pointerId, last: local(event) };
    element.setPointerCapture?.(event.pointerId);
  };
  const onPointerMove = (event: PointerEvent) => {
    if (!drag || event.pointerId !== drag.pointerId) return;
    const p = local(event);
    target.panBy({ x: p.x - drag.last.x, y: p.y - drag.last.y });
    drag.last = p;
  };
  const onPointerUp = (event: PointerEvent) => {
    if (drag && event.pointerId === drag.pointerId) drag = undefined;
  };
  const onContextMenu = (event: Event) => event.preventDefault();
  const onKeyDown = (event: KeyboardEvent) => {
    if (state === 'off' || isTyping(event.target)) return;
    if (event.code in PAN_KEYS) {
      held.add(event.code);
      event.preventDefault();
    } else if (event.code === 'Home') {
      target.fit();
      event.preventDefault();
    }
  };
  const onKeyUp = (event: KeyboardEvent) => held.delete(event.code);
  const onBlur = () => held.clear();

  element.addEventListener('wheel', onWheel, { passive: false });
  element.addEventListener('pointerdown', onPointerDown);
  element.addEventListener('pointermove', onPointerMove);
  element.addEventListener('pointerup', onPointerUp);
  element.addEventListener('pointercancel', onPointerUp);
  element.addEventListener('contextmenu', onContextMenu);
  keys.addEventListener('keydown', onKeyDown);
  keys.addEventListener('keyup', onKeyUp);
  keys.addEventListener('blur', onBlur);

  return {
    update(dtMs) {
      let x = 0;
      let y = 0;
      for (const code of held) {
        const dir = PAN_KEYS[code];
        if (dir) {
          x += dir.x;
          y += dir.y;
        }
      }
      if (x === 0 && y === 0) return;
      const distance = (KEY_PAN_PX_PER_SECOND * dtMs) / 1000;
      const length = Math.hypot(x, y);
      // Moving the view right drags the map left.
      target.panBy({ x: (-x / length) * distance, y: (-y / length) * distance });
    },
    set(next) {
      state = next;
      if (next === 'off') {
        held.clear();
        drag = undefined;
      }
    },
    detach() {
      element.removeEventListener('wheel', onWheel);
      element.removeEventListener('pointerdown', onPointerDown);
      element.removeEventListener('pointermove', onPointerMove);
      element.removeEventListener('pointerup', onPointerUp);
      element.removeEventListener('pointercancel', onPointerUp);
      element.removeEventListener('contextmenu', onContextMenu);
      keys.removeEventListener('keydown', onKeyDown);
      keys.removeEventListener('keyup', onKeyUp);
      keys.removeEventListener('blur', onBlur);
    },
  };
}

/** Keys typed into a text field aren't camera keys. */
function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}
