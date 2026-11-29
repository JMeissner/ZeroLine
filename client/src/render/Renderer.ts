import { Application } from 'pixi.js';

const BACKGROUND = 0x1b2016;

/** The battlefield canvas. M0: an empty field. Layers are added from M1 on. */
export class Renderer {
  private constructor(private readonly app: Application) {}

  static async mount(host: HTMLElement): Promise<Renderer> {
    const app = new Application();
    await app.init({ background: BACKGROUND, resizeTo: host, antialias: true });
    host.appendChild(app.canvas);
    return new Renderer(app);
  }

  destroy(): void {
    this.app.destroy(true);
  }
}
