import { Container, Graphics } from 'pixi.js';
import { bearingOf, mountOf } from '../bridge/snapshot';
import type { AgentPicture } from './agentPicture';
import type { Frame, Layer } from './Layer';
import { mortarParts } from './mounts';
import { MARKER } from './palette';
import { symbolsOn } from './symbols';

/** The tube's and the bipod's widths, m. */
const TUBE_M = 0.36;
const LEG_M = 0.12;

/**
 * The mortars set up on the ground (a mortar team's gunner, while his weapon is set up or
 * being set up: `mountOf`), under the soldiers' dots: a baseplate, the tube pointing where it
 * fires, and its bipod, in the map's ink; faint while it's still being set up. Few at once,
 * so it's redrawn every frame. Hidden while map symbols stand in for the squads.
 */
export class MountLayer implements Layer {
  readonly container = new Container();
  private readonly g = new Graphics();

  constructor(private readonly picture: AgentPicture) {
    this.container.addChild(this.g);
  }

  update({ snapshot, alpha, camera }: Frame): void {
    const g = this.g.clear();
    this.container.visible = !symbolsOn(camera.zoom);
    if (!snapshot || !this.container.visible) return;
    this.picture.update(snapshot, alpha);
    const { positions } = this.picture;
    const { words } = snapshot;
    const { stride, style, facing } = snapshot.fields;
    for (let i = 0; i < snapshot.agentCount; i++) {
      const mount = mountOf(words[i * stride + style] ?? 0);
      if (mount === 'none') continue;
      const at = { x: positions[2 * i] ?? 0, y: positions[2 * i + 1] ?? 0 };
      const parts = mortarParts(at, bearingOf(words[i * stride + facing] ?? 0), mount);
      if (!parts) continue;
      const ink = { color: MARKER, alpha: parts.alpha };
      g.circle(parts.plate.center.x, parts.plate.center.y, parts.plate.radius).fill(ink);
      for (const leg of parts.legs) g.moveTo(leg.from.x, leg.from.y).lineTo(leg.to.x, leg.to.y);
      g.stroke({ width: LEG_M, ...ink });
      g.moveTo(parts.tube.from.x, parts.tube.from.y).lineTo(parts.tube.to.x, parts.tube.to.y).stroke({ width: TUBE_M, cap: 'round', ...ink });
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
