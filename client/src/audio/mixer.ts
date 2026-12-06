// The mixer decides what plays; `AudioOut` only plays it. Each frame it takes the events of
// the snapshots since the last frame, the UI's cues and the camera, and returns the voices to
// start, the loops' levels, the music track and the ducking. Pure but for its own memory
// (cooldowns, voices playing, strikes' warnings waiting for their moment), so it runs in
// node tests.
//
// Limits count real time: at 4x the battle doesn't make four times the sounds. Voices are
// capped per category and in all, and the more important categories go first: warnings,
// strikes and demolitions, explosions, radio, shots, the interface.
import type { TickEvents, Vec2 } from '../bridge/protocol';
import { resolveCue, type SoundBank } from './bank';
import { type Cue, type CueContext, eventCue, ladder } from './cues';
import { Firefight, groupShots, type ShotEvent } from './firefight';
import { flat, place, type Placement, type View } from './space';

/** What the player is looking at: the battle, a menu over the battle behind it, or a pause. */
export type Scene = 'battle' | 'menu' | 'paused';

/** Something that hums while it exists (a vehicle, a drone): a loop key and where it is. */
export type LoopSource = { key: string; at: Vec2 };

export type MixInput = {
  /** Real time, ms. */
  nowMs: number;
  /** The newest sim tick. */
  tick: number;
  /** Sim seconds per real second (0 when paused). */
  speed: number;
  scene: Scene;
  view: View | undefined;
  /** The events of the snapshots since the last frame. */
  events: readonly TickEvents[];
  sources: readonly LoopSource[];
};

export type Voice = {
  sound: string;
  file: string;
  category: string;
  gain: number;
  pan: number;
  cutoffHz: number;
  rate: number;
  delayMs: number;
};

export type LoopLevel = { key: string; gain: number; pan: number; cutoffHz: number };

export type Frame = {
  voices: Voice[];
  loops: LoopLevel[];
  /** The music track to play (a key of `music.tracks`), if any. */
  music: string | undefined;
  /** The music's and the loops' gain under a warning: 1 when nothing ducks them. */
  duck: number;
};

type Candidate = { sound: string; cue: Cue; placement: Placement; gain: number };
type Waiting = { sound: string; cue: Cue; dueTick: number };

/** A voice's length before its file is decoded, s. */
const UNKNOWN_SECONDS = 1.5;
/** At most this long between two frames counts (a tab in the background). */
const MAX_FRAME_SECONDS = 1;
/** The first frame has none before it: it counts as this long. */
const FIRST_FRAME_SECONDS = 0.1;
/** The ambient loops play whenever the battle (or the one behind a menu) does. */
const AMBIENT = 'ambient:';

export class Mixer {
  private context: CueContext | undefined;
  private queued: Cue[] = [];
  private waiting: Waiting[] = [];
  private playing: { category: string; endsMs: number }[] = [];
  private lastStart = new Map<string, number>();
  private lastFile = new Map<string, string>();
  private durations = new Map<string, number>();
  private lastMs: number | undefined;
  private lastTick = 0;
  private duckUntilMs = 0;
  private readonly firefight: Firefight;

  constructor(
    private readonly bank: SoundBank,
    private readonly random: () => number = Math.random,
  ) {
    this.firefight = new Firefight(bank.firefight, bank.space);
  }

  /** A new battle (or the first): its content and map. Warnings still waiting are dropped. */
  setContext(context: CueContext): void {
    this.context = context;
    this.waiting = [];
    this.firefight.reset();
  }

  /** A file's length once decoded, s. */
  setDuration(file: string, seconds: number): void {
    this.durations.set(file, seconds);
  }

  /** A cue of the interface or a command, played at the next frame. */
  cue(cue: Cue): void {
    this.queued.push(cue);
  }

  frame(input: MixInput): Frame {
    const { nowMs, scene } = input;
    const seconds = this.lastMs === undefined ? FIRST_FRAME_SECONDS : Math.min(MAX_FRAME_SECONDS, Math.max(0, (nowMs - this.lastMs) / 1000));
    this.lastMs = nowMs;
    // The tick went back: a restart. Its warnings belong to the old battle.
    if (input.tick < this.lastTick) this.waiting = [];
    this.lastTick = input.tick;

    const candidates: Candidate[] = [];
    const add = (cue: Cue, sound: string, boost = 1) => {
      const def = this.bank.sounds[sound];
      if (!def) return;
      const placement = def.spatial && cue.at ? place(cue.at, input.view, this.bank.space) : flat(this.bank.space);
      candidates.push({ sound, cue, placement, gain: placement.gain * def.gain * boost });
    };
    for (const cue of this.queued) for (const sound of resolveCue(this.bank, cue.keys)) add(cue, sound);
    this.queued = [];

    const shots: ShotEvent[] = [];
    const ctx = this.context;
    if (ctx) {
      for (const { tick, events } of input.events) {
        for (const event of events) {
          if (event.kind === 'shot') {
            shots.push(event);
            continue;
          }
          const cue = eventCue(event, tick, ctx, this.bank.explosions);
          if (!cue) continue;
          for (const sound of resolveCue(this.bank, cue.keys)) {
            const lead = this.bank.sounds[sound]?.lead;
            const dueTick = lead !== undefined && cue.impactTick !== undefined ? cue.impactTick - Math.round(lead * ctx.ticksPerSecond) : tick;
            if (dueTick > input.tick) this.waiting.push({ sound, cue, dueTick });
            else add(cue, sound);
          }
        }
      }
      const due = this.waiting.filter((w) => w.dueTick <= input.tick);
      this.waiting = this.waiting.filter((w) => w.dueTick > input.tick);
      for (const w of due) add(w.cue, w.sound);
    }

    const groups = groupShots(shots, input.view, this.bank.firefight, this.bank.space);
    for (const g of groups.slice(0, this.bank.firefight.individual)) {
      const rel = g.side === ctx?.player ? 'own' : 'enemy';
      const keys = ladder('shot', ctx?.weapons[g.weapon], rel);
      const rate = rel === 'enemy' ? this.bank.firefight.enemyRate : 1;
      // A group of many shots plays a little louder than a lone one.
      const boost = Math.min(1.6, 1 + 0.15 * Math.log2(g.count));
      const cue: Cue = { keys, at: g.at, rate, impactTick: undefined };
      for (const sound of resolveCue(this.bank, keys)) add(cue, sound, boost);
    }
    const fire = this.firefight.add(groups, seconds, input.speed);

    return {
      voices: this.start(candidates, nowMs, scene),
      loops: this.loops(input, fire),
      music: this.musicFor(scene),
      duck: nowMs < this.duckUntilMs ? this.bank.music.duck : 1,
    };
  }

  /** The candidates that get a voice, the most important first. */
  private start(candidates: Candidate[], nowMs: number, scene: Scene): Voice[] {
    const { bank } = this;
    this.playing = this.playing.filter((p) => p.endsMs > nowMs);
    const priority = (c: Candidate) => bank.categories[bank.sounds[c.sound]?.category ?? '']?.priority ?? 0;
    candidates.sort((a, b) => priority(b) - priority(a) || b.gain - a.gain);
    const voices: Voice[] = [];
    for (const c of candidates) {
      const def = bank.sounds[c.sound];
      const category = def && bank.categories[def.category];
      if (!def || !category) continue;
      if (c.gain < bank.space.audible) continue;
      if (scene === 'menu' && category.inMenus === 'silent') continue;
      if (this.playing.length >= bank.maxVoices) break;
      if (this.playing.filter((p) => p.category === def.category).length >= category.voices) continue;
      // The same sound again within its cooldown waits; in the same frame it may stack.
      const last = this.lastStart.get(c.sound);
      if (last !== undefined && last !== nowMs && nowMs - last < category.cooldownMs) continue;
      const file = this.pick(c.sound, def.files);
      const rate = def.rate * c.cue.rate * (1 + (this.random() * 2 - 1) * def.pitch);
      const voice: Voice = {
        sound: c.sound,
        file,
        category: def.category,
        gain: c.gain * category.gain,
        pan: c.placement.pan,
        cutoffHz: c.placement.cutoffHz,
        rate,
        delayMs: def.delayMs,
      };
      const endsMs = nowMs + def.delayMs + (1000 * (this.durations.get(file) ?? UNKNOWN_SECONDS)) / Math.max(rate, 0.1);
      this.playing.push({ category: def.category, endsMs });
      this.lastStart.set(c.sound, nowMs);
      if (category.ducks) this.duckUntilMs = Math.max(this.duckUntilMs, endsMs);
      voices.push(voice);
    }
    return voices;
  }

  /** A variant of the sound, not the one it played last. */
  private pick(sound: string, files: readonly string[]): string {
    const last = this.lastFile.get(sound);
    const choices = files.length > 1 ? files.filter((f) => f !== last) : files;
    const file = choices[Math.floor(this.random() * choices.length)] ?? files[0] ?? '';
    this.lastFile.set(sound, file);
    return file;
  }

  /** Every loop's level: the ambience, the firefight, and the hum of what's on the map. */
  private loops(input: MixInput, fire: { gain: number; pan: number; cutoffHz: number }): LoopLevel[] {
    const { bank } = this;
    const silent = input.scene === 'paused';
    const out: LoopLevel[] = [];
    for (const [key, def] of Object.entries(bank.loops)) {
      if (key === bank.firefight.loop) {
        out.push({ key, gain: silent ? 0 : fire.gain * def.gain, pan: fire.pan, cutoffHz: fire.cutoffHz });
      } else if (key.startsWith(AMBIENT)) {
        out.push({ key, gain: silent ? 0 : def.gain, pan: 0, cutoffHz: bank.space.clearHz });
      } else {
        let sum = 0;
        let pan = 0;
        let cutoff = 0;
        for (const s of input.sources) {
          if (s.key !== key) continue;
          const p = place(s.at, input.view, bank.space);
          sum += p.gain;
          pan += p.gain * p.pan;
          cutoff += p.gain * p.cutoffHz;
        }
        // Several of a kind are louder than one, but not by their number.
        const gain = silent || sum === 0 ? 0 : Math.min(1, Math.sqrt(sum)) * def.gain;
        out.push({ key, gain, pan: sum > 0 ? pan / sum : 0, cutoffHz: sum > 0 ? cutoff / sum : bank.space.clearHz });
      }
    }
    return out;
  }

  private musicFor(scene: Scene): string | undefined {
    const track = scene === 'menu' ? 'menu' : 'battle';
    return track in this.bank.music.tracks ? track : undefined;
  }
}
