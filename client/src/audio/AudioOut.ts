// Plays what the mixer decided, through Web Audio. Nothing here chooses a sound.
//
//   voice ─ low-pass ─ pan ─ gain ─┬─ world ─ menu muffle ─┐
//   loop  ─ low-pass ─ pan ─ gain ─┘   (ducked loops)       ├─ effects ─┐
//   interface sounds (clear over menus) ────────────────────┘           ├─ master ─ compressor ─ limiter ─ out
//   music track ─ gain ─ music ─ duck ──────────────────────────────────┘
//
// The context starts on the player's first click or key (browsers keep audio off until
// then); the files load then.
import { bankFiles, type SoundBank } from './bank';
import type { Frame, MusicTrack, Scene } from './mixer';

/** The player's audio settings: volumes 0–100, and sound on or off. */
export type Volumes = { master: number; effects: number; music: number; sound: 'on' | 'off' };

/** How quickly a volume change or a pan settles, s (a time constant). */
const SETTLE = 0.05;
/** A cutoff this close to fully open needs no filter. */
const OPEN = 0.95;

type LoopVoice = { gain: GainNode; pan: StereoPannerNode; filter: BiquadFilterNode };
type Track = { id: number; source: AudioBufferSourceNode; gain: GainNode };

type Graph = {
  ctx: AudioContext;
  master: GainNode;
  effects: GainNode;
  music: GainNode;
  musicDuck: GainNode;
  world: GainNode;
  loopDuck: GainNode;
  menuFilter: BiquadFilterNode;
  menuGain: GainNode;
  ui: GainNode;
};

export class AudioOut {
  private graph: Graph | undefined;
  private buffers = new Map<string, AudioBuffer>();
  private loops = new Map<string, LoopVoice>();
  private track: Track | undefined;
  private volumes: Volumes = { master: 45, effects: 100, music: 60, sound: 'on' };

  /**
   * `urls` maps each file under content/sounds/ (`shots/rifle-1.ogg`) to where it's served;
   * `onDuration` hears each file's length once decoded (the mixer counts voices by it).
   */
  constructor(
    private readonly bank: SoundBank,
    private readonly urls: Readonly<Record<string, string>>,
    private readonly onDuration: (file: string, seconds: number) => void,
  ) {}

  /** Starts (or resumes) the audio context: call it from a click or a key press. */
  unlock(): void {
    if (this.graph) {
      if (this.graph.ctx.state === 'suspended') void this.graph.ctx.resume();
      return;
    }
    if (typeof AudioContext === 'undefined') return;
    this.graph = build(new AudioContext());
    this.applyVolumes();
    for (const file of bankFiles(this.bank)) void this.load(file);
  }

  setVolumes(volumes: Volumes): void {
    this.volumes = volumes;
    this.applyVolumes();
  }

  /** Starts the frame's voices and sets the loops, the music and the scene. */
  play(frame: Frame, scene: Scene): void {
    const g = this.graph;
    if (!g || g.ctx.state !== 'running') return;
    const now = g.ctx.currentTime;
    const menu = scene === 'menu';
    g.menuFilter.frequency.setTargetAtTime(menu ? this.bank.menu.muffledHz : this.bank.space.clearHz, now, 0.3);
    g.menuGain.gain.setTargetAtTime(menu ? this.bank.menu.gain : 1, now, 0.3);
    g.musicDuck.gain.setTargetAtTime(frame.duck, now, 0.15);
    g.loopDuck.gain.setTargetAtTime(frame.duck, now, 0.15);
    for (const v of frame.voices) {
      const buffer = this.buffers.get(v.file);
      const category = this.bank.categories[v.category];
      if (!buffer || !category) continue;
      const source = g.ctx.createBufferSource();
      source.buffer = buffer;
      source.playbackRate.value = v.rate;
      const gain = g.ctx.createGain();
      gain.gain.value = v.gain;
      const pan = g.ctx.createStereoPanner();
      pan.pan.value = v.pan;
      let head: AudioNode = source;
      if (v.cutoffHz < this.bank.space.clearHz * OPEN) {
        const filter = g.ctx.createBiquadFilter();
        filter.type = 'lowpass';
        filter.frequency.value = v.cutoffHz;
        head = head.connect(filter);
      }
      head.connect(pan).connect(gain).connect(category.inMenus === 'clear' ? g.ui : g.world);
      source.onended = () => gain.disconnect();
      source.start(now + v.delayMs / 1000);
    }
    for (const level of frame.loops) {
      const loop = this.loops.get(level.key) ?? this.startLoop(level.key);
      if (!loop) continue;
      const fade = (this.bank.loops[level.key]?.fadeSeconds ?? 1) / 3;
      loop.gain.gain.setTargetAtTime(level.gain, now, fade);
      loop.pan.pan.setTargetAtTime(level.pan, now, 0.3);
      loop.filter.frequency.setTargetAtTime(level.cutoffHz, now, 0.3);
    }
    this.setTrack(frame.music);
  }

  private applyVolumes(): void {
    const g = this.graph;
    if (!g) return;
    const now = g.ctx.currentTime;
    const v = this.volumes;
    g.master.gain.setTargetAtTime(v.sound === 'on' ? loudness(v.master) : 0, now, SETTLE);
    g.effects.gain.setTargetAtTime(loudness(v.effects), now, SETTLE);
    g.music.gain.setTargetAtTime(loudness(v.music), now, SETTLE);
  }

  private async load(file: string): Promise<void> {
    const g = this.graph;
    const url = this.urls[file];
    if (!g || !url) {
      console.warn(`No sound file content/sounds/${file}`);
      return;
    }
    try {
      const data = await (await fetch(url)).arrayBuffer();
      const buffer = await g.ctx.decodeAudioData(data);
      this.buffers.set(file, buffer);
      this.onDuration(file, buffer.duration);
    } catch (error) {
      console.warn(`Couldn't load content/sounds/${file}`, error);
    }
  }

  /** A loop starts silent once its file is there, and stays running. */
  private startLoop(key: string): LoopVoice | undefined {
    const g = this.graph;
    const def = this.bank.loops[key];
    const buffer = def && this.buffers.get(def.file);
    const category = def && this.bank.categories[def.category];
    if (!g || !def || !buffer || !category) return undefined;
    const source = g.ctx.createBufferSource();
    source.buffer = buffer;
    source.loop = true;
    const filter = g.ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = this.bank.space.clearHz;
    const pan = g.ctx.createStereoPanner();
    const gain = g.ctx.createGain();
    gain.gain.value = 0;
    source.connect(filter).connect(pan).connect(gain).connect(category.inMenus === 'clear' ? g.ui : g.loopDuck);
    // Each loop starts at a different point, so two of the same file don't line up.
    source.start(0, Math.random() * buffer.duration);
    const loop = { gain, pan, filter };
    this.loops.set(key, loop);
    return loop;
  }

  /** Crossfades to the mixer's track (or to silence). It plays once: the mixer picks the next. */
  private setTrack(music: MusicTrack | undefined): void {
    const g = this.graph;
    if (!g || this.track?.id === music?.id) return;
    const buffer = music && this.buffers.get(music.file);
    // The mixer picks only decoded files; one not here yet stays silent.
    if (music && !buffer) return;
    const now = g.ctx.currentTime;
    const fade = this.bank.music.fadeSeconds;
    const old = this.track;
    if (old) {
      old.gain.gain.setTargetAtTime(0, now, fade / 3);
      old.source.stop(now + fade * 2);
    }
    this.track = undefined;
    if (!music || !buffer) return;
    const source = g.ctx.createBufferSource();
    source.buffer = buffer;
    const gain = g.ctx.createGain();
    gain.gain.value = 0;
    gain.gain.setTargetAtTime(music.gain, now, fade / 3);
    source.connect(gain).connect(g.music);
    source.onended = () => gain.disconnect();
    source.start();
    this.track = { id: music.id, source, gain };
  }
}

/** A volume of 0–100 as a gain: squared, so the slider's middle sounds like the middle. */
export function loudness(volume: number): number {
  const v = Math.min(100, Math.max(0, volume)) / 100;
  return v * v;
}

function build(ctx: AudioContext): Graph {
  const gain = (value = 1) => {
    const g = ctx.createGain();
    g.gain.value = value;
    return g;
  };
  // Many voices at once never clip: a gentle compressor, then a hard limiter just under 0 dB.
  const compressor = ctx.createDynamicsCompressor();
  compressor.threshold.value = -18;
  compressor.knee.value = 12;
  compressor.ratio.value = 4;
  compressor.attack.value = 0.005;
  compressor.release.value = 0.25;
  const limiter = ctx.createDynamicsCompressor();
  limiter.threshold.value = -2;
  limiter.knee.value = 0;
  limiter.ratio.value = 20;
  limiter.attack.value = 0.001;
  limiter.release.value = 0.1;
  const master = gain(0);
  master.connect(compressor).connect(limiter).connect(ctx.destination);
  const effects = gain();
  effects.connect(master);
  const music = gain();
  const musicDuck = gain();
  music.connect(musicDuck).connect(master);
  const menuFilter = ctx.createBiquadFilter();
  menuFilter.type = 'lowpass';
  menuFilter.frequency.value = 20000;
  const menuGain = gain();
  const world = gain();
  world.connect(menuFilter).connect(menuGain).connect(effects);
  const loopDuck = gain();
  loopDuck.connect(world);
  const ui = gain();
  ui.connect(effects);
  return { ctx, master, effects, music, musicDuck, world, loopDuck, menuFilter, menuGain, ui };
}
