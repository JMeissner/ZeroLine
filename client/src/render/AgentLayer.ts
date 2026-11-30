import { Graphics, Particle, ParticleContainer, type Renderer, type Texture } from 'pixi.js';
import type { Catalog } from '../bridge/protocol';
import { type Snapshot, sideOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import { dotLook } from './dots';
import { interpolate } from './interpolate';
import type { Frame, Layer } from './Layer';

/** The smallest drawn size of one agent, in meters, so soldiers stay visible. */
const MIN_DOT_METERS = 0.9;
/** The dot texture is drawn this large (px) and scaled down, so it stays round. */
const TEXTURE_RADIUS = 8;
/** Marks a particle whose look hasn't been set yet. */
const UNSET = -1;

/** Every agent as one dot, drawn between its last two positions, sized by its unit's body,
 * tinted and scaled by its visual state (suppressed, pinned, routing; `dotLook`). */
export class AgentLayer implements Layer {
  readonly container: ParticleContainer;
  /** The container's particles, typed as `Particle` (the container only knows `IParticle`). */
  private readonly particles: Particle[] = [];
  private positions = new Float32Array(0);
  /** Per particle, the tint and scale it was last given. */
  private tints = new Int32Array(0);
  private scales = new Float32Array(0);
  private radii: readonly number[] = [];
  /** Squad slot → dot scale, for the snapshot it was built from. */
  private slotScales = new Map<number, number>();
  private scalesFor: Snapshot | undefined;

  private constructor(private readonly texture: Texture) {
    this.container = new ParticleContainer({ texture, dynamicProperties: { position: true, color: true, vertex: true } });
  }

  static create(renderer: Renderer): AgentLayer {
    const dot = new Graphics().circle(TEXTURE_RADIUS, TEXTURE_RADIUS, TEXTURE_RADIUS).fill(0xffffff);
    const texture = renderer.generateTexture(dot);
    dot.destroy();
    return new AgentLayer(texture);
  }

  /** Body radii come from the catalog (by unit index). */
  setCatalog(catalog: Catalog): void {
    this.radii = catalog.units.map((u) => u.radius);
    this.scalesFor = undefined;
  }

  update({ snapshot, alpha, marks }: Frame): void {
    const selected = marks.squad;
    if (!snapshot) return;
    this.resize(snapshot.agentCount);
    interpolate(snapshot, alpha, this.positions);
    const slotScales = this.scalesOf(snapshot);
    const selectedSlot = selected ? selected.index & 0xffff : UNSET;

    const { particles } = this;
    const { words } = snapshot;
    const { stride, style } = snapshot.fields;
    const fallback = MIN_DOT_METERS / (2 * TEXTURE_RADIUS);
    for (let i = 0; i < snapshot.agentCount; i++) {
      const p = particles[i];
      if (!p) break;
      p.x = this.positions[2 * i] ?? 0;
      p.y = this.positions[2 * i + 1] ?? 0;
      const packed = words[i * stride + style] ?? 0;
      const slot = squadSlotOf(packed);
      const look = dotLook(sideOf(packed), visualOf(packed), slot === selectedSlot);
      if (this.tints[i] !== look.tint) {
        this.tints[i] = look.tint;
        p.tint = look.tint;
      }
      const scale = (slotScales.get(slot) ?? fallback) * look.scale;
      if (this.scales[i] !== scale) {
        this.scales[i] = scale;
        p.scaleX = scale;
        p.scaleY = scale;
      }
    }
  }

  /** Squad slot → particle scale, rebuilt once per snapshot. */
  private scalesOf(snapshot: Snapshot): Map<number, number> {
    if (this.scalesFor !== snapshot) {
      this.slotScales.clear();
      for (const squad of snapshot.squads) {
        const meters = Math.max(MIN_DOT_METERS, 2 * (this.radii[squad.unit] ?? 0));
        this.slotScales.set(squad.ref.index & 0xffff, meters / (2 * TEXTURE_RADIUS));
      }
      this.scalesFor = snapshot;
    }
    return this.slotScales;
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
