import { Graphics, Particle, ParticleContainer, Rectangle, type Renderer, Texture } from 'pixi.js';
import { mountOf, squadSlotOf, visualOf } from '../bridge/snapshot';
import { type AgentPicture, dotMeters } from './agentPicture';
import { DOT_STATE, MARKER } from './palette';
import type { Frame, Layer } from './Layer';
import { FRAME_H, FRAME_W, MARKERS, markerPlacement, silhouette } from './markers';
import { symbolsOn } from './symbols';
import type { Marker } from './unitLooks';

/** Rows between atlas frames, px, so a frame doesn't bleed into the next when scaled. */
const FRAME_PAD = 4;

/**
 * The small dark silhouette above each soldier of an MG team, AT team, assault squad or
 * engineer squad (their `UnitLook` is `marked`), and above a crew's gunner (a mortar team's
 * first soldier, `crew`: the snapshot lists agents in the order the sim picks him from,
 * so when he falls the next one shows the tube; while he has it set up, it's on the ground
 * instead, MountLayer's): one particle per marked agent, from a
 * four-frame atlas drawn at startup. It follows its dot and shrinks with it (a pinned
 * soldier's); its color is the map's ink, whatever his side or state (the dot shows those).
 * Hidden while map symbols stand in for the squads (zoomed out).
 */
export class MarkerLayer implements Layer {
  readonly container: ParticleContainer;
  private readonly particles: Particle[] = [];
  /** Per particle, the marker it shows. */
  private shown: Marker[] = [];

  private constructor(
    private readonly atlas: Texture,
    private readonly frames: Record<Marker, Texture>,
    private readonly picture: AgentPicture,
  ) {
    this.container = new ParticleContainer({ texture: atlas, dynamicProperties: { position: true, vertex: true, uvs: true } });
  }

  static create(renderer: Renderer, picture: AgentPicture): MarkerLayer {
    const g = new Graphics();
    MARKERS.forEach((m, k) => {
      for (const polygon of silhouette(m)) g.poly(polygon.map((v, i) => (i % 2 === 1 ? v + k * (FRAME_H + FRAME_PAD) : v)));
    });
    g.fill(0xffffff);
    const height = MARKERS.length * (FRAME_H + FRAME_PAD);
    const atlas = renderer.generateTexture({ target: g, frame: new Rectangle(0, 0, FRAME_W, height), resolution: 1, antialias: true });
    g.destroy();
    const frame = (k: number) => new Texture({ source: atlas.source, frame: new Rectangle(0, k * (FRAME_H + FRAME_PAD), FRAME_W, FRAME_H) });
    const frames = Object.fromEntries(MARKERS.map((m, k) => [m, frame(k)])) as Record<Marker, Texture>;
    return new MarkerLayer(atlas, frames, picture);
  }

  update({ snapshot, alpha, camera }: Frame): void {
    this.container.visible = !symbolsOn(camera.zoom);
    if (!snapshot || !this.container.visible) return;
    const { picture } = this;
    picture.update(snapshot, alpha);
    const { positions } = picture;
    const { words } = snapshot;
    const { stride, style } = snapshot.fields;
    let n = 0;
    const manned = new Set<number>();
    for (let i = 0; i < snapshot.agentCount; i++) {
      const packed = words[i * stride + style] ?? 0;
      const slot = squadSlotOf(packed);
      const body = picture.body(slot);
      if (body.look.kind === 'crew') {
        if (manned.has(slot)) continue;
        manned.add(slot);
        if (mountOf(packed) !== 'none') continue;
      } else if (body.look.kind !== 'marked') continue;
      const p = this.particle(n);
      const marker = body.look.marker;
      if (this.shown[n] !== marker) {
        this.shown[n] = marker;
        p.texture = this.frames[marker];
      }
      const dot = dotMeters(body.radius) * DOT_STATE[visualOf(packed)].scale;
      const { dy, scale } = markerPlacement(dot);
      p.x = positions[2 * i] ?? 0;
      p.y = (positions[2 * i + 1] ?? 0) + dy;
      p.scaleX = scale;
      p.scaleY = scale;
      n++;
    }
    this.trim(n);
  }

  /** The `n`th particle, made if there are fewer. */
  private particle(n: number): Particle {
    const existing = this.particles[n];
    if (existing) return existing;
    const p = new Particle({ texture: this.frames.mg, anchorX: 0.5, anchorY: 0.5, tint: MARKER });
    this.particles.push(p);
    this.shown.push('mg');
    this.container.addParticle(p);
    return p;
  }

  /** Keeps `n` particles. */
  private trim(n: number): void {
    if (this.particles.length <= n) return;
    this.container.removeParticles(n, this.particles.length);
    this.particles.length = n;
    this.shown.length = n;
  }

  destroy(): void {
    this.container.destroy();
    for (const t of Object.values(this.frames)) t.destroy();
    this.atlas.destroy(true);
  }
}
