import { type PointerEvent, useRef } from 'react';
import type { MapPicture, WorldRect } from '../../state/store';

/** How a sector is washed: not (yours), held by the enemy, or contested. */
export type Wash = 'none' | 'enemy' | 'contested';

export type MapViewProps = {
  picture: MapPicture;
  /** Per sector, in map order. */
  washes: readonly Wash[];
  /** The sectors to keep, outlined. */
  keep: readonly number[];
  /** The camera's view (m), as a dark rectangle. */
  view?: WorldRect | undefined;
  /** A click or drag: the world point under the pointer (m). */
  onLook?: ((point: { x: number; y: number }) => void) | undefined;
  label: string;
};

/**
 * The map in small (plan M11.1, Decision 8), as SVG in cell units: the terrain picture
 * with the roads stroked over it, each sector washed in its holder's color (enemy-held stronger than contested), the
 * sectors to keep outlined, and the camera's view. For the minimap and the mission cards.
 */
export function MapView({ picture, washes, keep, view, onLook, label }: MapViewProps) {
  const svg = useRef<SVGSVGElement>(null);
  const dragging = useRef(false);
  const { width, height, cellSize } = picture;
  const kept = new Set(keep);
  const look = (event: PointerEvent<SVGSVGElement>) => {
    const box = svg.current?.getBoundingClientRect();
    if (!box || !onLook || box.width === 0 || box.height === 0) return;
    // The picture keeps its aspect inside the box: find the drawn area.
    const scale = Math.min(box.width / width, box.height / height);
    const left = box.left + (box.width - width * scale) / 2;
    const top = box.top + (box.height - height * scale) / 2;
    const x = Math.min(width, Math.max(0, (event.clientX - left) / scale)) * cellSize;
    const y = Math.min(height, Math.max(0, (event.clientY - top) / scale)) * cellSize;
    onLook({ x, y });
  };
  return (
    <svg
      ref={svg}
      className={onLook ? 'map-view interactive' : 'map-view'}
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={label}
      onPointerDown={(e) => {
        if (!onLook || e.button !== 0) return;
        dragging.current = true;
        e.currentTarget.setPointerCapture?.(e.pointerId);
        look(e);
      }}
      onPointerMove={(e) => {
        if (dragging.current) look(e);
      }}
      onPointerUp={() => (dragging.current = false)}
      onPointerCancel={() => (dragging.current = false)}
    >
      <image href={picture.terrain} x="0" y="0" width={width} height={height} preserveAspectRatio="none" className="map-terrain" />
      {picture.roads.map((r, i) => (
        <path key={`road-${i}`} d={r.path} strokeWidth={r.width} className="map-road" />
      ))}
      {picture.sectors.map((d, i) => {
        const wash = washes[i] ?? 'none';
        return wash === 'none' ? null : <path key={i} d={d} className={`wash wash-${wash}`} />;
      })}
      {picture.borders
        .filter((b) => kept.has(b.a) !== kept.has(b.b))
        .map((b) => (
          <path key={`${b.a}:${b.b}`} d={b.path} className="keep-line" vectorEffect="non-scaling-stroke" />
        ))}
      {view && (
        <rect
          className="camera-view"
          data-testid="minimap-view"
          x={view.x / cellSize}
          y={view.y / cellSize}
          width={view.width / cellSize}
          height={view.height / cellSize}
          vectorEffect="non-scaling-stroke"
        />
      )}
    </svg>
  );
}
