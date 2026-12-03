// Paints a display list (`content/maps/<name>.drawing.json`, or the editor's live compile)
// into Pixi objects, in meters (plan M11.3a, Decision 5). Every decision about the look was
// made by map-source; this only draws fills, strokes and text, as its SVG writer does.
import { Container, Graphics, Text } from 'pixi.js';
import type { Drawing, Figure, Point } from '../../bridge/mapSource';
import { dashes } from './dashes';
import { MAP_FONT } from './font';

/** Text is set this many px per meter and scaled down, so it stays sharp at the closest zoom
 * (`MAX_ZOOM`, 12 px a meter). */
const TEXT_PX_PER_M = 12;

/** A drawing's three parts, each in its own container: the ground (background, areas, lines,
 * contours, roads), the buildings and bridges as they stand intact, and the text. */
export type PaintedDrawing = { ground: Container; structures: Container; labels: Container };

export function paintDrawing(drawing: Drawing): PaintedDrawing {
  return { ground: paintGround(drawing), structures: paintFigures(drawing.structures), labels: paintFigures(drawing.labels) };
}

/** The background, and the ground's figures over it. */
export function paintGround(drawing: Drawing): Container {
  const ground = new Container();
  const background = new Graphics().rect(0, 0, drawing.width, drawing.height).fill(drawing.background);
  ground.addChild(background, paintFigures(drawing.ground));
  return ground;
}

/** Figures in order: shapes into shared `Graphics`, text as its own objects. */
export function paintFigures(figures: readonly Figure[]): Container {
  const out = new Container();
  let shapes: Graphics | undefined;
  for (const f of figures) {
    if (f.kind === 'text') {
      shapes = undefined;
      out.addChild(text(f));
      continue;
    }
    if (!shapes) {
      shapes = new Graphics();
      out.addChild(shapes);
    }
    if (f.kind === 'fill') fill(shapes, f);
    else stroke(shapes, f);
  }
  return out;
}

type Fill = Extract<Figure, { kind: 'fill' }>;
type Stroke = Extract<Figure, { kind: 'stroke' }>;
type Label = Extract<Figure, { kind: 'text' }>;

function fill(g: Graphics, f: Fill): void {
  if (f.points.length < 3) return;
  g.poly(flat(f.points), true).fill({ color: f.color, alpha: f.alpha });
}

/** Solid lines with round caps, dashed ones with square-cut dashes; joins round. */
function stroke(g: Graphics, f: Stroke): void {
  const dashed = (f.dash?.length ?? 0) > 0;
  const style = { width: f.width, color: f.color, alpha: f.alpha, join: 'round', cap: dashed ? 'butt' : 'round' } as const;
  if (!dashed) {
    if (f.points.length < 2) return;
    g.poly(flat(f.points), f.closed).stroke(style);
    return;
  }
  for (const piece of dashes(f.points, f.closed, f.dash ?? [])) {
    if (piece.length >= 2) g.poly(flat(piece), false).stroke(style);
  }
}

/** Centered on its point, turned clockwise by its angle, the halo under the letters. */
function text(f: Label): Text {
  const label = new Text({
    text: f.text,
    anchor: 0.5,
    style: {
      fontFamily: [MAP_FONT, 'sans-serif'],
      fontSize: f.size * TEXT_PX_PER_M,
      fill: f.color,
      ...(f.halo && { stroke: { color: f.halo.color, width: 2 * f.halo.width * TEXT_PX_PER_M, join: 'round' } }),
    },
  });
  label.scale.set(1 / TEXT_PX_PER_M);
  label.position.set(f.at[0], f.at[1]);
  label.angle = f.angle;
  return label;
}

function flat(points: readonly Point[]): number[] {
  return points.flatMap((p) => [p[0], p[1]]);
}
