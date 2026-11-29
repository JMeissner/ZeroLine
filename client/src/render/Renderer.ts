import { Application, Container, Graphics } from 'pixi.js';
import type { Bounds } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import { AgentLayer } from './AgentLayer';
import { alphaAt } from './interpolate';

const BACKGROUND = 0x1b2016;
const GROUND = 0x262d1f;
/** Space around the battlefield when it's fitted to the window, in px. */
const MARGIN = 16;

type Latest = { snapshot: Snapshot; tickMs: number; receivedAtMs: number };

/**
 * The battlefield canvas. M1: the ground and the agents, fitted to the window.
 * The `Layer` interface and the camera come in M2, with the terrain layer.
 */
export class Renderer {
  private readonly world = new Container();
  private readonly agents: AgentLayer;
  private latest: Latest | undefined;
  private fittedTo = { width: 0, height: 0 };

  private constructor(
    private readonly app: Application,
    private readonly bounds: Bounds,
  ) {
    this.agents = AgentLayer.create(app.renderer);
    const ground = new Graphics().rect(0, 0, bounds.width, bounds.height).fill(GROUND);
    this.world.addChild(ground, this.agents.container);
    app.stage.addChild(this.world);
    app.ticker.add(() => this.frame());
  }

  static async mount(host: HTMLElement, bounds: Bounds): Promise<Renderer> {
    const app = new Application();
    await app.init({ background: BACKGROUND, resizeTo: host, antialias: true });
    host.appendChild(app.canvas);
    return new Renderer(app, bounds);
  }

  /** The newest snapshot; it's drawn interpolated over the next `tickMs`. */
  setSnapshot(snapshot: Snapshot, tickMs: number): void {
    this.latest = { snapshot, tickMs, receivedAtMs: performance.now() };
  }

  fps(): number {
    return this.app.ticker.FPS;
  }

  destroy(): void {
    this.agents.destroy();
    this.app.destroy(true);
  }

  private frame(): void {
    this.fitIfResized();
    const latest = this.latest;
    if (!latest) return;
    this.agents.update(latest.snapshot, alphaAt(performance.now(), latest.receivedAtMs, latest.tickMs));
  }

  private fitIfResized(): void {
    const { width, height } = this.app.screen;
    if (width === this.fittedTo.width && height === this.fittedTo.height) return;
    this.fittedTo = { width, height };
    const scale = Math.max(
      0.01,
      Math.min((width - 2 * MARGIN) / this.bounds.width, (height - 2 * MARGIN) / this.bounds.height),
    );
    this.world.scale.set(scale);
    this.world.position.set((width - this.bounds.width * scale) / 2, (height - this.bounds.height * scale) / 2);
  }
}
