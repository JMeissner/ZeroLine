// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { type Camera, fit, panBy, zoomAt } from './camera';
import { attachCameraInput, type CameraInput, type CameraTarget } from './cameraInput';

const VIEW = { width: 800, height: 600 };
const MAP = { width: 640, height: 400 };

/** A camera target backed by the pure camera functions, as the renderer does it. */
class TestCamera implements CameraTarget {
  camera: Camera = fit(VIEW, MAP);
  fits = 0;
  zoomAt(screen: { x: number; y: number }, factor: number): void {
    this.camera = zoomAt(this.camera, screen, factor, VIEW, MAP);
  }
  panBy(delta: { x: number; y: number }): void {
    this.camera = panBy(this.camera, delta, VIEW, MAP);
  }
  fit(): void {
    this.fits += 1;
    this.camera = fit(VIEW, MAP);
  }
}

describe('camera input', () => {
  let canvas: HTMLCanvasElement;
  let target: TestCamera;
  let input: CameraInput;

  beforeEach(() => {
    canvas = document.createElement('canvas');
    document.body.appendChild(canvas);
    target = new TestCamera();
    input = attachCameraInput(canvas, window, target);
  });

  afterEach(() => {
    input.detach();
    canvas.remove();
  });

  const pointer = (type: string, button: number, x: number, y: number) =>
    canvas.dispatchEvent(new PointerEvent(type, { button, clientX: x, clientY: y, pointerId: 1, bubbles: true }));

  it('zooms in on wheel up, and out on wheel down', () => {
    const wheel = new WheelEvent('wheel', { deltaY: -200, clientX: 400, clientY: 300, cancelable: true });
    canvas.dispatchEvent(wheel);
    expect(target.camera.zoom).toBeGreaterThan(fit(VIEW, MAP).zoom);
    expect(wheel.defaultPrevented).toBe(true);

    canvas.dispatchEvent(new WheelEvent('wheel', { deltaY: 400, clientX: 400, clientY: 300 }));
    expect(target.camera.zoom).toBe(fit(VIEW, MAP).zoom); // back to the fitted limit
  });

  it('pans on right-drag, and ignores left-drag', () => {
    target.camera = { center: { x: 320, y: 200 }, zoom: 4 };
    pointer('pointerdown', 0, 100, 100);
    pointer('pointermove', 0, 140, 100);
    expect(target.camera.center).toEqual({ x: 320, y: 200 });

    pointer('pointerdown', 2, 100, 100);
    pointer('pointermove', 2, 140, 120);
    expect(target.camera.center).toEqual({ x: 310, y: 195 }); // 40 px, 20 px at 4 px/m
    pointer('pointerup', 2, 140, 120);
    pointer('pointermove', 2, 400, 400);
    expect(target.camera.center).toEqual({ x: 310, y: 195 });
  });

  it('leaves a right drag with Ctrl to the tools', () => {
    target.camera = { center: { x: 320, y: 200 }, zoom: 4 };
    canvas.dispatchEvent(new PointerEvent('pointerdown', { button: 2, ctrlKey: true, clientX: 100, clientY: 100, pointerId: 1, bubbles: true }));
    pointer('pointermove', 2, 140, 120);
    expect(target.camera.center).toEqual({ x: 320, y: 200 });
  });

  it('suppresses the context menu on the canvas', () => {
    const menu = new MouseEvent('contextmenu', { cancelable: true });
    canvas.dispatchEvent(menu);
    expect(menu.defaultPrevented).toBe(true);
  });

  it('pans with held keys at a constant screen speed, and Home fits the map', () => {
    target.camera = { center: { x: 320, y: 200 }, zoom: 4 };
    window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyD' }));
    input.update(100);
    const afterOne = target.camera.center.x;
    expect(afterOne).toBeGreaterThan(320);
    input.update(100);
    expect(target.camera.center.x - afterOne).toBeCloseTo(afterOne - 320, 6);

    window.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyD' }));
    input.update(100);
    expect(target.camera.center.x - afterOne).toBeCloseTo(afterOne - 320, 6);

    window.dispatchEvent(new KeyboardEvent('keydown', { code: 'Home' }));
    expect(target.fits).toBe(1);
    expect(target.camera).toEqual(fit(VIEW, MAP));
  });

  it('ignores keys typed into a text field', () => {
    const field = document.createElement('input');
    document.body.appendChild(field);
    field.dispatchEvent(new KeyboardEvent('keydown', { code: 'Home', bubbles: true }));
    expect(target.fits).toBe(0);
    field.remove();
  });
});
