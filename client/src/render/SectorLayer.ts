import { Container, Graphics, Text } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef } from '../bridge/protocol';
import { edges } from './edges';
import { labelCells } from './labels';
import type { Layer, Frame } from './Layer';
import { SECTOR_LABEL, SECTOR_LINE } from './palette';

const LINE_ALPHA = 0.45;
const LABEL_PX = 12;

/**
 * Sector borders and names, in a debug look until M7's territory wash. Lines are one
 * screen pixel wide and labels a fixed screen size at every zoom.
 */
export class SectorLayer implements Layer {
  readonly container = new Container();
  private readonly labels: Text[] = [];

  constructor(map: MapDef, sectors: Grid<number>) {
    const { cellSize } = map;
    const lines = new Graphics();
    for (const s of edges(sectors)) {
      lines.moveTo(s.x0 * cellSize, s.y0 * cellSize).lineTo(s.x1 * cellSize, s.y1 * cellSize);
    }
    lines.stroke({ width: 1, color: SECTOR_LINE, alpha: LINE_ALPHA, pixelLine: true });
    this.container.addChild(lines);

    labelCells(sectors, map.sectors.length).forEach((cell, i) => {
      const sector = map.sectors[i];
      if (!cell || !sector) return;
      const label = new Text({
        text: sector.name,
        anchor: 0.5,
        style: {
          fontFamily: 'system-ui, sans-serif',
          fontSize: LABEL_PX,
          fill: SECTOR_LABEL,
          stroke: { color: 0x000000, width: 3, alpha: 0.6 },
        },
      });
      label.position.set((cell.x + 0.5) * cellSize, (cell.y + 0.5) * cellSize);
      this.labels.push(label);
      this.container.addChild(label);
    });
  }

  update(frame: Frame): void {
    const scale = 1 / frame.camera.zoom;
    for (const label of this.labels) label.scale.set(scale);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }
}
