import { BufferImageSource, Container, Graphics, Sprite, Texture } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { Catalog, MapDef } from '../bridge/protocol';
import type { Frame, Layer } from './Layer';
import { DEPLOY_DIM, DEPLOY_DIM_ALPHA, ENTRY_ARROW } from './palette';

/** An entry arrow's size, in screen px. */
const ARROW_PX = 14;

/** Writes the veil into `out` (premultiplied RGBA, one texel per map cell): dark outside
 * the deployment sectors, clear inside. */
export function dimPixels(sectors: Grid<number>, deploy: readonly number[], out: Uint8Array): void {
  const inside = new Set(deploy);
  const a = Math.round(DEPLOY_DIM_ALPHA * 255);
  const r = Math.round(((DEPLOY_DIM >> 16) & 0xff) * DEPLOY_DIM_ALPHA);
  const g = Math.round(((DEPLOY_DIM >> 8) & 0xff) * DEPLOY_DIM_ALPHA);
  const b = Math.round((DEPLOY_DIM & 0xff) * DEPLOY_DIM_ALPHA);
  sectors.cells.forEach((sector, i) => {
    const dim = !inside.has(sector);
    out[4 * i] = dim ? r : 0;
    out[4 * i + 1] = dim ? g : 0;
    out[4 * i + 2] = dim ? b : 0;
    out[4 * i + 3] = dim ? a : 0;
  });
}

/**
 * In prep: everything outside the player's deployment area dimmed, and the attacker's entry
 * points as arrows at the map's edge. Hidden once the assault starts.
 */
export class DeploymentLayer implements Layer {
  readonly container = new Container();
  private readonly arrows = new Graphics();

  constructor(
    private readonly map: MapDef,
    sectors: Grid<number>,
    catalog: Catalog,
  ) {
    const pixels = new Uint8Array(sectors.width * sectors.height * 4);
    dimPixels(sectors, catalog.mission.deploy, pixels);
    const source = new BufferImageSource({
      resource: pixels,
      width: sectors.width,
      height: sectors.height,
      format: 'rgba8unorm',
      scaleMode: 'nearest',
      alphaMode: 'premultiplied-alpha',
    });
    const veil = new Sprite(new Texture({ source }));
    veil.scale.set(map.cellSize);
    this.container.addChild(veil, this.arrows);
    this.container.visible = false;
  }

  update({ snapshot, camera }: Frame): void {
    const prep = snapshot?.phase === 'prep';
    this.container.visible = prep;
    if (!prep) return;
    const g = this.arrows.clear();
    const s = ARROW_PX / camera.zoom;
    const east = (this.map.width * this.map.cellSize) / 2;
    for (const { at } of this.map.entries) {
      // Pointing into the map, from the edge it's on.
      const dir = at.x >= east ? -1 : 1;
      g.poly([at.x, at.y - s / 2, at.x + dir * s, at.y, at.x, at.y + s / 2]).fill({ color: ENTRY_ARROW, alpha: 0.9 });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
