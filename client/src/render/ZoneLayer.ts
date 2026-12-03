import { Container, Graphics, Text } from 'pixi.js';
import type { CellArea, MapDef } from '../bridge/protocol';
import { Side, sameRef, zonesShown } from '../bridge/snapshot';
import type { Frame, Layer } from './Layer';
import { LABEL_HALO, PREVIEW_BLOCKED, PREVIEW_OK, ZONE_FILL_ALPHA, ZONE_LABEL, ZONE_SELECTED_ALPHA, ZONE_TINT } from './palette';

const LINE_PX = 1;
const SELECTED_PX = 2;
const LABEL_PX = 11;

/** A zone's label: how many squads hold it. */
export function zoneLabel(squads: number): string {
  return squads === 1 ? '1 squad' : `${squads} squads`;
}

/**
 * The viewer's zones (`zonesShown`: every one in prep, the held ones after): outlined
 * rectangles with a light fill in the side's color, the selected one brighter, each
 * labeled with how many squads hold it. And the zone a tool is dragging (red where it
 * can't go), in any phase. `drawn` counts the zones drawn (the canvas's `data-zones`).
 */
export class ZoneLayer implements Layer {
  readonly container = new Container();
  private readonly graphics = new Graphics();
  private readonly labels: Text[] = [];
  /** How many zones the last frame drew. */
  drawn = 0;

  constructor(private readonly map: MapDef) {
    this.container.addChild(this.graphics);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const g = this.graphics.clear();
    const px = 1 / camera.zoom;
    const zones = snapshot ? zonesShown(snapshot) : [];
    this.drawn = zones.length;
    // Zones are the viewer's own (both sides' in the `all` view, drawn as the defender's).
    const tint = ZONE_TINT[snapshot?.viewer === Side.Attacker ? 1 : 0];
    zones.forEach((zone, i) => {
      const selected = sameRef(zone.ref, marks.zone);
      this.rect(g, zone.area)
        .fill({ color: tint, alpha: selected ? ZONE_SELECTED_ALPHA : ZONE_FILL_ALPHA })
        .stroke({ width: (selected ? SELECTED_PX : LINE_PX) * px, color: tint });
      const label = this.label(i);
      label.text = zoneLabel(zone.squads);
      label.visible = true;
      label.scale.set(px);
      const { x, y, width } = zone.area;
      label.position.set((x + width / 2) * this.map.cellSize, y * this.map.cellSize - 2 * px);
    });
    for (let i = zones.length; i < this.labels.length; i++) {
      const label = this.labels[i];
      if (label) label.visible = false;
    }
    const shape = marks.shape;
    if (shape?.kind === 'zone') {
      const color = shape.blocked ? PREVIEW_BLOCKED : PREVIEW_OK;
      this.rect(g, shape.area).fill({ color, alpha: 0.15 }).stroke({ width: SELECTED_PX * px, color });
    }
  }

  private rect(g: Graphics, a: CellArea): Graphics {
    const s = this.map.cellSize;
    return g.rect(a.x * s, a.y * s, a.width * s, a.height * s);
  }

  private label(i: number): Text {
    let label = this.labels[i];
    if (!label) {
      label = new Text({
        text: '',
        anchor: { x: 0.5, y: 1 },
        style: {
          fontFamily: 'system-ui, sans-serif',
          fontSize: LABEL_PX,
          fill: ZONE_LABEL,
          stroke: { color: LABEL_HALO, width: 3, alpha: 0.85, join: 'round' },
        },
      });
      this.labels.push(label);
      this.container.addChild(label);
    }
    return label;
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
