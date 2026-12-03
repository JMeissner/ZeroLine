// The sim grid view: each cell in the colour of the terrain the simulation will see, tinted
// by its sector so sector edges show, and buildings and bridges as the cells they cover.
import { BufferImageSource, Container, Graphics, Sprite, Texture } from 'pixi.js';
import { decodeSectors, decodeTerrain } from '../../bridge/mapGrid';
import type { MapDef, Terrain } from '../../bridge/protocol';

const TERRAIN: Record<Terrain, [number, number, number]> = {
  open: [206, 200, 168],
  road: [250, 250, 250],
  forest: [86, 140, 74],
  water: [96, 150, 214],
  ford: [150, 196, 230],
  hill: [196, 150, 98],
};
/** How strongly a sector's hue shows over the terrain colour. */
const TINT = 0.22;
const BUILDING = 0x6b5e4b;
const BRIDGE = 0x3b3b3b;

/** Six hues that differ from their neighbours in the list. */
const HUES: [number, number, number][] = [
  [230, 60, 60],
  [60, 120, 230],
  [240, 190, 40],
  [150, 60, 200],
  [40, 190, 170],
  [240, 120, 40],
];

export function gridView(map: MapDef): Container {
  const terrain = decodeTerrain(map);
  const sectors = decodeSectors(map);
  const pixels = new Uint8Array(map.width * map.height * 4);
  terrain.cells.forEach((t, i) => {
    const base = TERRAIN[t];
    const hue = HUES[(sectors.cells[i] ?? 0) % HUES.length] ?? base;
    for (let c = 0; c < 3; c++) pixels[i * 4 + c] = Math.round((base[c] ?? 0) * (1 - TINT) + (hue[c] ?? 0) * TINT);
    pixels[i * 4 + 3] = 255;
  });
  const source = new BufferImageSource({ resource: pixels, width: map.width, height: map.height, scaleMode: 'nearest' });
  const sprite = new Sprite(new Texture({ source }));
  sprite.scale.set(map.cellSize);
  const out = new Container();
  const g = new Graphics();
  for (const d of map.destructibles) {
    const a = d.area;
    g.rect(a.x * map.cellSize, a.y * map.cellSize, a.width * map.cellSize, a.height * map.cellSize).fill({ color: d.kind === 'bridge' ? BRIDGE : BUILDING, alpha: 0.75 });
  }
  out.addChild(sprite, g);
  return out;
}
