// How the fog's veil is drawn smooth (`FogLayer`), by the GPU: the sight grid's hidden cells
// (1) and seen cells (0) are blurred, so its steps melt into curves; the blurred field is
// upsampled with a Catmull-Rom filter to TEXELS_PER_CELL texels a cell, and the veil fades
// in around its half-way contour. A seen patch much smaller than the blur fades out of the veil. The fog
// itself is unchanged: this is how it looks, not what is seen. The numbers and the shaders'
// source are here; `FogLayer` runs them.
import type { SightGridInfo } from '../bridge/protocol';
import { fogVisible } from '../bridge/snapshot';

/** How far the sight grid's steps are smoothed away: the blur's standard deviation, m. */
const BLUR_M = 6;
/** How wide the veil's edge fades, m. */
const EDGE_M = 4;
/** Veil texels per sight cell along each axis (a 4 m cell → 2 m texels), drawn with linear
 * filtering. */
export const TEXELS_PER_CELL = 2;

export type VeilShape = {
  /** The blur's standard deviation, cells. */
  sigma: number;
  /** The blur's reach either way, cells: three standard deviations. */
  radius: number;
  /** The soft edge's range of the blurred field: veiled from `from` (clear) to `to` (fully). */
  from: number;
  to: number;
};

export function veilShape(grid: SightGridInfo): VeilShape {
  const sigma = BLUR_M / grid.cellSize;
  // Across a straight edge the blurred field rises with slope 1 / (σ √(2π)) per cell.
  const half = EDGE_M / grid.cellSize / (sigma * Math.sqrt(2 * Math.PI)) / 2;
  return { sigma, radius: Math.max(1, Math.ceil(3 * sigma)), from: 0.5 - half, to: 0.5 + half };
}

/** The fog bitset (one bit per sight cell, set where seen) as RGBA texels, one per cell: red
 * 255 where hidden, 0 where seen; alpha 255. */
export function hiddenTexels(fog: Uint32Array, grid: SightGridInfo, out: Uint8Array): void {
  const { width, height } = grid;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = 4 * (y * width + x);
      out[i] = fogVisible(fog, width, x, y) ? 0 : 255;
      out[i + 3] = 255;
    }
  }
}

/** Every pass draws a quad: `aPosition` in its target's units, `aUV` from 0 to 1. */
export const VEIL_VERTEX = `#version 300 es
in vec2 aPosition;
in vec2 aUV;
out vec2 vUV;
uniform mat3 uProjectionMatrix;
uniform mat3 uWorldTransformMatrix;
uniform mat3 uTransformMatrix;
void main() {
  mat3 mvp = uProjectionMatrix * uWorldTransformMatrix * uTransformMatrix;
  gl_Position = vec4((mvp * vec3(aPosition, 1.0)).xy, 0.0, 1.0);
  vUV = aUV;
}
`;

/** One cell of the grid blurred along `uStep` (a row or a column) with a Gaussian of
 * `radius` cells either way; cells past the border repeat it. */
export function blurFragment(radius: number): string {
  return `#version 300 es
precision highp float;
in vec2 vUV;
out vec4 finalColor;
uniform sampler2D uInput;
uniform vec2 uSize;
uniform vec2 uStep;
uniform float uSigma;
const int RADIUS = ${radius};
void main() {
  ivec2 size = ivec2(uSize);
  ivec2 cell = ivec2(floor(vUV * uSize));
  ivec2 step = ivec2(uStep);
  float sum = 0.0;
  float total = 0.0;
  for (int d = -RADIUS; d <= RADIUS; d++) {
    float w = exp(-float(d * d) / (2.0 * uSigma * uSigma));
    sum += texelFetch(uInput, clamp(cell + d * step, ivec2(0), size - 1), 0).r * w;
    total += w;
  }
  float v = sum / total;
  finalColor = vec4(v, v, v, 1.0);
}
`;
}

/** The veil at a texel: the blurred field there (Catmull-Rom over the 4 × 4 cells
 * around it), through the soft edge into the fog's color, premultiplied. */
export const VEIL_FRAGMENT = `#version 300 es
precision highp float;
in vec2 vUV;
out vec4 finalColor;
uniform sampler2D uField;
uniform vec2 uSize;
uniform float uFrom;
uniform float uTo;
uniform vec3 uFog;
uniform float uAlpha;
vec4 catmullRom(float f) {
  float f2 = f * f;
  float f3 = f2 * f;
  return vec4(-f3 + 2.0 * f2 - f, 3.0 * f3 - 5.0 * f2 + 2.0, -3.0 * f3 + 4.0 * f2 + f, f3 - f2) / 2.0;
}
void main() {
  ivec2 size = ivec2(uSize);
  // Cell coordinates where cell i's center is at i.
  vec2 at = vUV * uSize - 0.5;
  vec2 i = floor(at);
  vec4 wx = catmullRom(at.x - i.x);
  vec4 wy = catmullRom(at.y - i.y);
  float v = 0.0;
  for (int y = 0; y < 4; y++) {
    float row = 0.0;
    for (int x = 0; x < 4; x++) {
      row += texelFetch(uField, clamp(ivec2(i) + ivec2(x - 1, y - 1), ivec2(0), size - 1), 0).r * wx[x];
    }
    v += row * wy[y];
  }
  float t = clamp((v - uFrom) / (uTo - uFrom), 0.0, 1.0);
  float a = t * t * (3.0 - 2.0 * t) * uAlpha;
  finalColor = vec4(uFog * a, a);
}
`;
