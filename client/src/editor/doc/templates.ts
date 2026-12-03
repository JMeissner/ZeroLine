// Tracing images under the map (`maps-src/templates/<map>/templates.json` and the images
// beside it): never read by the compiler or the game. A template lies with its top-left
// corner at `at` (m), `width` meters wide, turned by `angle` degrees about that corner; its
// height follows the image's aspect (height / width), known once the image has loaded.
import type { Point } from './doc';

export type Template = {
  id: string;
  /** The image's file name in the map's templates folder. */
  file: string;
  at: Point;
  width: number;
  /** Degrees, clockwise, about `at`. */
  angle: number;
  /** 0 to 1. */
  opacity: number;
  shown: boolean;
  locked: boolean;
};

/** A template is drawn at least this wide (m), so it can always be picked again. */
export const MIN_WIDTH = 1;
export const DEFAULT_OPACITY = 0.5;

const radians = (deg: number) => (deg * Math.PI) / 180;

/** A point in the template's frame (m from its corner, along its edges) in the map's. */
export function toWorld(t: Template, local: Point): Point {
  const a = radians(t.angle);
  const [c, s] = [Math.cos(a), Math.sin(a)];
  return [t.at[0] + local[0] * c - local[1] * s, t.at[1] + local[0] * s + local[1] * c];
}

/** A point of the map in the template's frame. */
export function toLocal(t: Template, p: Point): Point {
  const a = radians(t.angle);
  const [c, s] = [Math.cos(a), Math.sin(a)];
  const [dx, dy] = [p[0] - t.at[0], p[1] - t.at[1]];
  return [dx * c + dy * s, -dx * s + dy * c];
}

/** The corners, clockwise from `at`. */
export function corners(t: Template, aspect: number): Point[] {
  const h = t.width * aspect;
  return [toWorld(t, [0, 0]), toWorld(t, [t.width, 0]), toWorld(t, [t.width, h]), toWorld(t, [0, h])];
}

export function contains(t: Template, aspect: number, p: Point): boolean {
  const [u, v] = toLocal(t, p);
  return u >= 0 && v >= 0 && u <= t.width && v <= t.width * aspect;
}

/** The smallest axis-aligned box around it: `[x0, y0, x1, y1]`. */
export function box(t: Template, aspect: number): [number, number, number, number] {
  const cs = corners(t, aspect);
  const xs = cs.map((p) => p[0]);
  const ys = cs.map((p) => p[1]);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}

export function moved(t: Template, d: Point): Template {
  return { ...t, at: [t.at[0] + d[0], t.at[1] + d[1]] };
}

/** Scaled by `factor` about a point of the map, which stays where it is. */
export function scaledAbout(t: Template, factor: number, pivot: Point): Template {
  const f = Math.max(factor, MIN_WIDTH / t.width);
  return { ...t, at: [pivot[0] + (t.at[0] - pivot[0]) * f, pivot[1] + (t.at[1] - pivot[1]) * f], width: t.width * f };
}

/** Rescaled so the two points `a` and `b` (m, on the template as it lies now) end up
 * `distance` meters apart, about `a`. */
export function scaledByTwoPoints(t: Template, a: Point, b: Point, distance: number): Template | string {
  const measured = Math.hypot(b[0] - a[0], b[1] - a[1]);
  if (!(measured > 0)) return 'Click two different points';
  if (!(distance > 0)) return 'The distance must be more than 0 m';
  return scaledAbout(t, distance / measured, a);
}

/** A new template for an image, centred on `centre`, as wide as the map. */
export function placed(id: string, file: string, centre: Point, mapWidth: number, aspect: number): Template {
  const width = Math.max(MIN_WIDTH, mapWidth);
  return { id, file, at: [centre[0] - width / 2, centre[1] - (width * aspect) / 2], width, angle: 0, opacity: DEFAULT_OPACITY, shown: true, locked: false };
}

/** `t1`, `t2`, …: the first id no template has. */
export function nextTemplateId(list: readonly Template[]): string {
  let n = list.length + 1;
  while (list.some((t) => t.id === `t${n}`)) n++;
  return `t${n}`;
}

/** A file name for an upload: lowercase, plain, and unlike the others. */
export function imageName(original: string, taken: readonly string[]): string {
  const dot = original.lastIndexOf('.');
  const ext = (dot > 0 ? original.slice(dot + 1) : 'png').toLowerCase().replace('jpeg', 'jpg');
  const stem =
    (dot > 0 ? original.slice(0, dot) : original)
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '') || 'image';
  const safeExt = ['png', 'jpg', 'webp'].includes(ext) ? ext : 'png';
  let name = `${stem}.${safeExt}`;
  for (let n = 2; taken.includes(name); n++) name = `${stem}-${n}.${safeExt}`;
  return name;
}

/** Reads a sidecar's text, keeping what's well formed. */
export function parseTemplates(text: string): Template[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return [];
  }
  const list = (parsed as { templates?: unknown }).templates;
  if (!Array.isArray(list)) return [];
  const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
  return list.flatMap((raw): Template[] => {
    const r = raw as Partial<Record<keyof Template, unknown>>;
    if (typeof r.id !== 'string' || typeof r.file !== 'string' || !Array.isArray(r.at)) return [];
    return [
      {
        id: r.id,
        file: r.file,
        at: [num(r.at[0], 0), num(r.at[1], 0)],
        width: Math.max(MIN_WIDTH, num(r.width, 100)),
        angle: num(r.angle, 0),
        opacity: Math.min(1, Math.max(0, num(r.opacity, DEFAULT_OPACITY))),
        shown: r.shown !== false,
        locked: r.locked === true,
      },
    ];
  });
}

export function templatesText(list: readonly Template[]): string {
  return `${JSON.stringify({ templates: list }, null, 2)}\n`;
}
