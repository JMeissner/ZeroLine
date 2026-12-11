import { AlphaFilter, Container, Graphics } from 'pixi.js';
import type { Catalog, Vec2 } from '../bridge/protocol';
import { type Coverage, coverage, type Emphasis } from './coverage';
import type { Frame, Layer } from './Layer';
import { AIM_RANGE, AIR_RING, RANGE_RING, REACH_FILL_ALPHA, SIGHT_RING } from './palette';
import { dashedArcs, wedgePolygon } from './strikes';

/** Line widths in screen px, constant at every zoom. */
const FAINT_PX = 1;
const FIRM_PX = 1.5;
/** How strongly a faint or firm ring is drawn. */
const ALPHA: Record<Emphasis, { fire: number; sight: number; reach: number }> = {
  faint: { fire: 0.55, sight: 0.4, reach: 0.55 },
  firm: { fire: 0.9, sight: 0.75, reach: 0.9 },
};
/** A dashed ring's dash and gap together, m, and the most dashes one has. */
const DASH_M = 8;
const MOST_DASHES = 96;

/**
 * How far the player's squads see and fire, and how far its artillery reaches, so a defense
 * can be planned by what it covers. In prep each squad's weapon range is ringed and the
 * ground it covers tinted (all of it together, so overlaps don't darken), an emplaced gun's
 * as its wedge, a mortar's with the ring it can't fire within; its sight dashed; each
 * artillery gun's reach dashed. An AA squad's reach into the air is a sky-blue ring (wider
 * where an own radar cues it to its far range), an air search radar's range a dashed one
 * (plan M19). The selected squad or building is drawn firmer, and after
 * prep only it is. What a tool is about to place is ringed where it would stand. Over the
 * fog, under the units. Redrawn only when what it shows, or the zoom, changes.
 */
export class ReachLayer implements Layer {
  readonly container = new Container();
  private readonly fills = new Container();
  private readonly fill = new Graphics();
  private readonly lines = new Graphics();
  private drawnKey = '';

  constructor(
    private readonly catalog: Catalog,
    private readonly cellSize: number,
  ) {
    this.fills.addChild(this.fill);
    this.fills.filters = [new AlphaFilter({ alpha: REACH_FILL_ALPHA })];
    this.container.addChild(this.fills, this.lines);
  }

  update({ snapshot, marks, camera }: Frame): void {
    const list = coverage(snapshot, marks, this.catalog, this.cellSize);
    const key = `${camera.zoom.toFixed(4)}|${list.map(keyOf).join(';')}`;
    if (key === this.drawnKey) return;
    this.drawnKey = key;
    const fill = this.fill.clear();
    const lines = this.lines.clear();
    this.fills.visible = list.some((c) => c.kind === 'squad');
    const px = 1 / camera.zoom;
    for (const c of list) {
      if (c.kind === 'building') {
        this.dashed(lines, c.center, c.reach, c.emphasis, AIM_RANGE, ALPHA[c.emphasis].reach, px);
        continue;
      }
      if (c.kind === 'tower') {
        this.dashed(lines, c.center, c.sight, c.emphasis, SIGHT_RING, ALPHA[c.emphasis].sight, px);
        continue;
      }
      if (c.kind === 'radar') {
        this.dashed(lines, c.center, c.range, c.emphasis, AIR_RING, ALPHA[c.emphasis].reach, px);
        continue;
      }
      if (c.kind === 'air') {
        const width = (c.emphasis === 'firm' ? FIRM_PX : FAINT_PX) * px * (c.cued ? 1.5 : 1);
        lines.circle(c.center.x, c.center.y, c.range).stroke({ width, color: AIR_RING, alpha: ALPHA[c.emphasis].fire });
        continue;
      }
      const width = (c.emphasis === 'firm' ? FIRM_PX : FAINT_PX) * px;
      const alpha = ALPHA[c.emphasis];
      const { center, fire } = c;
      if (fire.range > 0) {
        if (fire.kind === 'wedge') {
          const polygon = wedgePolygon(center, fire.toward, fire.arc, fire.range);
          fill.poly(polygon).fill(RANGE_RING);
          lines.poly(polygon).stroke({ width, color: RANGE_RING, alpha: alpha.fire });
        } else {
          fill.circle(center.x, center.y, fire.range).fill(RANGE_RING);
          lines.circle(center.x, center.y, fire.range).stroke({ width, color: RANGE_RING, alpha: alpha.fire });
        }
      }
      if (c.minRange > 0) this.dashed(lines, center, c.minRange, c.emphasis, RANGE_RING, alpha.fire, px);
      if (c.sight > 0) this.dashed(lines, center, c.sight, c.emphasis, SIGHT_RING, alpha.sight, px);
    }
  }

  destroy(): void {
    this.container.destroy({ children: true });
  }

  private dashed(g: Graphics, at: Vec2, radius: number, emphasis: Emphasis, color: number, alpha: number, px: number): void {
    const dashes = Math.min(MOST_DASHES, Math.max(12, Math.round((2 * Math.PI * radius) / DASH_M)));
    for (const [a, b] of dashedArcs(dashes)) g.moveTo(at.x + Math.cos(a) * radius, at.y + Math.sin(a) * radius).arc(at.x, at.y, radius, a, b);
    g.stroke({ width: (emphasis === 'firm' ? FIRM_PX : FAINT_PX) * px, color, alpha });
  }
}

/** What a coverage is drawn from, to the half meter: when it's the same, nothing's redrawn. */
function keyOf(c: Coverage): string {
  const at = `${Math.round(c.center.x * 2)},${Math.round(c.center.y * 2)},${c.emphasis}`;
  if (c.kind === 'building') return `b${at},${c.reach}`;
  if (c.kind === 'tower') return `t${at},${c.sight}`;
  if (c.kind === 'radar') return `r${at},${c.range}`;
  if (c.kind === 'air') return `a${at},${c.range},${c.cued}`;
  const { fire } = c;
  const aim = fire.kind === 'wedge' ? `w${Math.round(Math.atan2(fire.toward.y - c.center.y, fire.toward.x - c.center.x) * 100)},${fire.arc}` : 'r';
  return `s${at},${c.sight},${fire.range},${c.minRange},${aim}`;
}
