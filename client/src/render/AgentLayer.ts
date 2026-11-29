import { Graphics, Particle, ParticleContainer, type Renderer, type Texture } from 'pixi.js';
import { type Side, sideOf } from '../bridge/snapshot';
import { interpolate } from './interpolate';
import type { Frame, Layer } from './Layer';

/** Drawn size of one agent, in meters (world units). */
const DOT_METERS = 0.9;
/** The dot texture is drawn this large (px) and scaled down, so it stays round. */
const TEXTURE_RADIUS = 8;
/** Placeholder palette; the final one comes in M12. */
const SIDE_TINT: Record<Side, number> = { 0: 0x8cc4ff, 1: 0xff8466 };
/** Marks a particle whose tint hasn't been set yet. */
const NO_SIDE = 0xff;

/** Every agent as one dot, drawn between its last two positions. */
export class AgentLayer implements Layer {
  readonly container: ParticleContainer;
  /** The container's particles, typed as `Particle` (the container only knows `IParticle`). */
  private readonly particles: Particle[] = [];
  private positions = new Float32Array(0);
  private sides = new Uint8Array(0);

  private constructor(private readonly texture: Texture) {
    this.container = new ParticleContainer({ texture, dynamicProperties: { position: true, color: true } });
  }

  static create(renderer: Renderer): AgentLayer {
    const dot = new Graphics().circle(TEXTURE_RADIUS, TEXTURE_RADIUS, TEXTURE_RADIUS).fill(0xffffff);
    const texture = renderer.generateTexture(dot);
    dot.destroy();
    return new AgentLayer(texture);
  }

  update({ snapshot, alpha }: Frame): void {
    if (!snapshot) return;
    this.resize(snapshot.agentCount);
    interpolate(snapshot, alpha, this.positions);

    const { particles } = this;
    const { words } = snapshot;
    const { stride, style } = snapshot.fields;
    for (let i = 0; i < snapshot.agentCount; i++) {
      const p = particles[i];
      if (!p) break;
      p.x = this.positions[2 * i] ?? 0;
      p.y = this.positions[2 * i + 1] ?? 0;
      const side = sideOf(words[i * stride + style] ?? 0);
      if (this.sides[i] !== side) {
        this.sides[i] = side;
        p.tint = SIDE_TINT[side];
      }
    }
  }

  /** Keeps exactly one particle per agent. */
  private resize(count: number): void {
    const { particles } = this;
    if (particles.length > count) {
      this.container.removeParticles(count, particles.length);
      particles.length = count;
    }
    if (this.positions.length < 2 * count) {
      this.positions = new Float32Array(2 * count);
      const sides = new Uint8Array(count).fill(NO_SIDE);
      sides.set(this.sides.subarray(0, Math.min(this.sides.length, particles.length)));
      this.sides = sides;
    }
    const scale = DOT_METERS / (2 * TEXTURE_RADIUS);
    while (particles.length < count) {
      const particle = new Particle({ texture: this.texture, anchorX: 0.5, anchorY: 0.5, scaleX: scale, scaleY: scale });
      this.sides[particles.length] = NO_SIDE; // a new particle gets its tint on this update
      particles.push(particle);
      this.container.addParticle(particle);
    }
  }

  destroy(): void {
    this.container.destroy();
    this.texture.destroy(true);
  }
}
