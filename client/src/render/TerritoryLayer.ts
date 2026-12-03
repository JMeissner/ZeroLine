import { Container, Graphics, Text } from 'pixi.js';
import type { Grid } from '../bridge/mapGrid';
import type { MapDef, TickEvents } from '../bridge/protocol';
import { type SectorView, Side, type Viewer } from '../bridge/snapshot';
import { labelCells } from './labels';
import type { Frame, Layer } from './Layer';
import {
  FLAG_POLE,
  FRONT_LINE,
  LABEL_HALO,
  SECTOR_FLASH_ALPHA,
  SECTOR_LABEL,
  SECTOR_LINE,
  SIDE_TINT,
} from './palette';
import { type Border, borders, captureAlpha, flashStrength, frontLine, markers, sectorKey, sectorRuns, washAlpha } from './territory';

const LABEL_PX = 12;
/** The front line's width, and the other borders', in screen px. */
const FRONT_PX = 3;
const QUIET_ALPHA = 0.35;
/** A sector that changes hands flashes in its new holder's color for this long. */
const FLASH_MS = 1500;
/** A flag's height, in screen px. */
const MARKER_PX = 14;

/** One sector's drawing: its wash, the taker's progress over it, and its flash. */
type SectorDrawing = { wash: Graphics; capture: Graphics; flash: Graphics; key: number | undefined };

/**
 * Territory over the map (design §B.2): each enemy-held sector washed in its holder's
 * color (own ground has no wash), the capture progress as the taker's color rising over
 * it, a contested sector pulsing; the
 * front line (borders between sectors different sides hold) bold, the other borders thin;
 * a flash when a sector changes hands; the viewer's flags at its rally points (dimmed when
 * cut off) and chevrons at the attacker's forward spawn points. Names at a fixed screen
 * size. Shapes are built once; only tints and alphas change, and lines when a holder or
 * the zoom does.
 */
export class TerritoryLayer implements Layer {
  readonly container = new Container();
  private readonly sectors: SectorDrawing[] = [];
  private readonly borders: Border[];
  private readonly lines = new Graphics();
  private readonly marks = new Graphics();
  private readonly labels: Text[] = [];
  /** What the lines were drawn for: holders and zoom. */
  private drawnFor = '';
  /** Per sector: when it last changed hands (ms, `performance.now`) and to whom. */
  private readonly flashes = new Map<number, { side: Side; at: number }>();
  /** Per sector: its rally point (m). */
  private readonly rally: ({ x: number; y: number } | undefined)[];

  constructor(
    private readonly map: MapDef,
    grid: Grid<number>,
  ) {
    const { cellSize } = map;
    const shape = (runs: ReturnType<typeof sectorRuns>[number]) => {
      const g = new Graphics();
      for (const r of runs) g.rect(r.x * cellSize, r.y * cellSize, r.length * cellSize, cellSize);
      return g.fill({ color: 0xffffff });
    };
    for (const runs of sectorRuns(grid, map.sectors.length)) {
      const drawing = { wash: shape(runs), capture: shape(runs), flash: shape(runs), key: undefined };
      drawing.wash.alpha = 0;
      drawing.capture.alpha = 0;
      drawing.flash.alpha = 0;
      this.sectors.push(drawing);
      this.container.addChild(drawing.wash, drawing.capture, drawing.flash);
    }
    this.borders = borders(grid);
    this.rally = map.sectors.map((_, i) =>
      map.rallyPoints.find((r) => {
        const x = Math.min(grid.width - 1, Math.max(0, Math.floor(r.at.x / cellSize)));
        const y = Math.min(grid.height - 1, Math.max(0, Math.floor(r.at.y / cellSize)));
        return grid.cells[y * grid.width + x] === i;
      })?.at,
    );
    this.container.addChild(this.lines, this.marks);

    labelCells(grid, map.sectors.length).forEach((cell, i) => {
      const sector = map.sectors[i];
      if (!cell || !sector) return;
      const label = new Text({
        text: sector.name,
        anchor: 0.5,
        style: {
          fontFamily: 'system-ui, sans-serif',
          fontSize: LABEL_PX,
          fill: SECTOR_LABEL,
          stroke: { color: LABEL_HALO, width: 3, alpha: 0.85, join: 'round' },
        },
      });
      label.position.set((cell.x + 0.5) * cellSize, (cell.y + 0.5) * cellSize);
      this.labels.push(label);
      this.container.addChild(label);
    });
  }

  /** The steps behind a snapshot: a sector that changed hands flashes. */
  addEvents(events: readonly TickEvents[]): void {
    for (const { events: list } of events) {
      for (const e of list) {
        if (e.kind === 'sectorTaken') {
          this.flashes.set(e.sector, { side: e.by === 'defender' ? Side.Defender : Side.Attacker, at: performance.now() });
        }
      }
    }
  }

  update({ snapshot, camera }: Frame): void {
    const scale = 1 / camera.zoom;
    for (const label of this.labels) label.scale.set(scale);
    const sectors = snapshot?.sectors ?? [];
    if (sectors.length !== this.sectors.length) return;
    const now = performance.now();
    const viewer = snapshot?.viewer ?? 'all';
    sectors.forEach((s, i) => this.drawSector(i, s, viewer, now));
    this.drawLines(sectors, camera.zoom);
    this.drawMarkers(sectors, viewer, camera.zoom);
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  private drawSector(i: number, s: SectorView, viewer: Viewer, now: number): void {
    const d = this.sectors[i];
    if (!d) return;
    const key = sectorKey(s);
    if (key !== d.key) {
      d.key = key;
      d.wash.tint = SIDE_TINT[s.holder];
      d.capture.tint = SIDE_TINT[s.holder === Side.Defender ? Side.Attacker : Side.Defender];
    }
    d.wash.alpha = washAlpha(s, viewer, now);
    d.capture.alpha = captureAlpha(s, viewer, now);
    const flash = this.flashes.get(i);
    const strength = flash ? flashStrength(now - flash.at, FLASH_MS) : 0;
    if (flash && strength === 0) this.flashes.delete(i);
    if (flash) d.flash.tint = SIDE_TINT[flash.side];
    d.flash.alpha = strength * SECTOR_FLASH_ALPHA;
  }

  private drawLines(sectors: readonly SectorView[], zoom: number): void {
    const holders = sectors.map((s) => s.holder);
    const drawnFor = `${holders.join('')}@${zoom.toFixed(3)}`;
    if (drawnFor === this.drawnFor) return;
    this.drawnFor = drawnFor;
    const { cellSize } = this.map;
    const { front, quiet } = frontLine(this.borders, holders);
    const g = this.lines.clear();
    const path = (list: readonly Border[]) => {
      for (const border of list) {
        for (const s of border.segments) g.moveTo(s.x0 * cellSize, s.y0 * cellSize).lineTo(s.x1 * cellSize, s.y1 * cellSize);
      }
    };
    path(quiet);
    g.stroke({ width: 1, color: SECTOR_LINE, alpha: QUIET_ALPHA, pixelLine: true });
    path(front);
    g.stroke({ width: FRONT_PX / zoom, color: FRONT_LINE, alpha: 0.9, cap: 'round' });
  }

  private drawMarkers(sectors: readonly SectorView[], viewer: Viewer, zoom: number): void {
    const g = this.marks.clear();
    const size = MARKER_PX / zoom;
    sectors.forEach((s, i) => {
      const at = this.rally[i];
      if (!at) return;
      for (const m of markers(s, viewer)) {
        if (m.kind === 'flag') {
          const alpha = m.dim ? 0.35 : 0.95;
          g.moveTo(at.x, at.y).lineTo(at.x, at.y - size).stroke({ width: 1.5 / zoom, color: FLAG_POLE, alpha });
          g.poly([at.x, at.y - size, at.x + size * 0.7, at.y - size * 0.8, at.x, at.y - size * 0.6]).fill({
            color: SIDE_TINT[m.side],
            alpha,
          });
        } else {
          // Pointing west, into the defender's ground: where the attacker's waves come out.
          const w = size * 0.5;
          for (const dx of [0, w * 0.8]) {
            g.moveTo(at.x + dx + w * 0.5, at.y - w).lineTo(at.x + dx - w * 0.5, at.y).lineTo(at.x + dx + w * 0.5, at.y + w);
          }
          g.stroke({ width: 2.5 / zoom, color: SIDE_TINT[Side.Attacker], alpha: 0.95, cap: 'round', join: 'round' });
        }
      }
    });
  }
}
