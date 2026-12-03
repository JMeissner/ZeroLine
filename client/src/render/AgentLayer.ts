import { Graphics, Particle, ParticleContainer, type Renderer, type Texture } from 'pixi.js';
import { sideOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import { type AgentPicture, drawnDotMeters } from './agentPicture';
import { dotLook } from './dots';
import type { Frame, Layer } from './Layer';

/** The dot texture is drawn this large (px) and scaled down, so it stays round. */
const TEXTURE_RADIUS = 8;
/** Marks a particle whose look hasn't been set yet. */
const UNSET = -1;

/** Every foot soldier as one dot, drawn between his last two positions, sized by his
 * unit's body, tinted and scaled by his visual state (suppressed, pinned, routing;
 * `dotLook`). A vehicle keeps its particle, at scale 0, so particles stay one per agent:
 * `VehicleLayer` draws it. */
export class AgentLayer implements Layer {
  readonly container: ParticleContainer;
  /** The container's particles, typed as `Particle` (the container only knows `IParticle`). */
  private readonly particles: Particle[] = [];
  /** Per particle, the tint and scale it was last given. */
  private tints = new Int32Array(0);
  private scales = new Float32Array(0);

  private constructor(
    private readonly texture: Texture,
    private readonly picture: AgentPicture,
  ) {
    this.container = new ParticleContainer({ texture, dynamicProperties: { position: true, color: true, vertex: true } });
  }

  static create(renderer: Renderer, picture: AgentPicture): AgentLayer {
    const dot = new Graphics().circle(TEXTURE_RADIUS, TEXTURE_RADIUS, TEXTURE_RADIUS).fill(0xffffff);
    const texture = renderer.generateTexture(dot);
    dot.destroy();
    return new AgentLayer(texture, picture);
  }

  update({ snapshot, alpha, marks }: Frame): void {
    const selected = marks.squad;
    if (!snapshot) return;
    this.resize(snapshot.agentCount);
    const { picture } = this;
    picture.update(snapshot, alpha);
    const selectedSlot = selected ? selected.index & 0xffff : UNSET;

    const { particles } = this;
    const { positions } = picture;
    const { words } = snapshot;
    const { stride, style } = snapshot.fields;
    for (let i = 0; i < snapshot.agentCount; i++) {
      const p = particles[i];
      if (!p) break;
      p.x = positions[2 * i] ?? 0;
      p.y = positions[2 * i + 1] ?? 0;
      const packed = words[i * stride + style] ?? 0;
      const slot = squadSlotOf(packed);
      const body = picture.body(slot);
      const look = dotLook(sideOf(packed), visualOf(packed), slot === selectedSlot);
      if (this.tints[i] !== look.tint) {
        this.tints[i] = look.tint;
        p.tint = look.tint;
      }
      const scale = (drawnDotMeters(body) / (2 * TEXTURE_RADIUS)) * look.scale;
      if (this.scales[i] !== scale) {
        this.scales[i] = scale;
        p.scaleX = scale;
        p.scaleY = scale;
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
    if (this.tints.length < count) {
      const tints = new Int32Array(count).fill(UNSET);
      tints.set(this.tints.subarray(0, Math.min(this.tints.length, particles.length)));
      this.tints = tints;
      const scales = new Float32Array(count).fill(UNSET);
      scales.set(this.scales.subarray(0, Math.min(this.scales.length, particles.length)));
      this.scales = scales;
    }
    while (particles.length < count) {
      const particle = new Particle({ texture: this.texture, anchorX: 0.5, anchorY: 0.5 });
      // A new particle gets its tint and scale on this update.
      this.tints[particles.length] = UNSET;
      this.scales[particles.length] = UNSET;
      particles.push(particle);
      this.container.addParticle(particle);
    }
  }

  destroy(): void {
    this.container.destroy();
    this.texture.destroy(true);
  }
}
