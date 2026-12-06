// The sound bank: `content/sounds.json` parsed and checked. Every sound the game plays is
// looked up here by a cue key (`shot:rifle`, `squadBroke:own`, `ui:click`), so a new weapon,
// unit or ability needs a JSON entry, not code. A file is swapped by replacing it under
// content/sounds/ or by pointing its sound at another file.

/** How a category's sounds behave over a menu (the battle behind the title runs on). */
export type InMenus = 'muffled' | 'silent' | 'clear';

export type CategoryDef = {
  /** Higher plays first when voices run short: warnings over shots over clicks. */
  priority: number;
  /** At most this many of the category's voices at once. */
  voices: number;
  /** The same sound doesn't start again within this many ms (real time). */
  cooldownMs: number;
  gain: number;
  inMenus: InMenus;
  /** Its sounds are placed in the world by default (pan, distance, muffling). */
  spatial: boolean;
  /** While one of its sounds plays, the music and the loops step back. */
  ducks: boolean;
};

export type SoundDef = {
  category: string;
  /** Paths under content/sounds/; one is picked per play (never the same twice running). */
  files: string[];
  gain: number;
  /** Random playback-rate spread, ± (0.05 = ±5 %). */
  pitch: number;
  rate: number;
  spatial: boolean;
  /** For a strike's warning: starts this many (sim) seconds before the first impact. */
  lead: number | undefined;
  /** Starts this many ms after its cue (a collapse after the blast). */
  delayMs: number;
};

export type LoopDef = { category: string; file: string; gain: number; fadeSeconds: number };

export type SpaceDef = {
  /** Pan at the screen's edge, 0–1. */
  pan: number;
  /** Gain at the screen's edge (1 in the middle). */
  edgeGain: number;
  /** Offscreen, the gain falls by e every this many half-screens past the edge... */
  offscreenFalloff: number;
  /** ...but never below this: fighting offscreen stays faintly audible. */
  offscreenFloor: number;
  /** View widths (m) between which zooming out quiets and muffles everything. */
  nearView: number;
  farView: number;
  zoomQuiet: number;
  zoomMuffle: number;
  /** Muffling added per half-screen past the edge. */
  distanceMuffle: number;
  clearHz: number;
  muffledHz: number;
  /** Quieter than this isn't played at all. */
  audible: number;
};

export type FirefightDef = {
  /** The loop the shots that aren't heard one by one feed. */
  loop: string;
  /** The loudest shot groups per frame played one by one. */
  individual: number;
  /** Shots are grouped per weapon, side and cell of a grid this many cells across the view. */
  grid: number;
  /** Weighted shots per sim second that bring the loop to half. */
  shotsForHalf: number;
  smoothSeconds: number;
  /** The enemy's shots play at this rate, so the sides sound apart. */
  enemyRate: number;
};

export type ExplosionDef = { radius: number; exponent: number; minRate: number; maxRate: number };

/** A music slot: the tracks one is picked from (never the one playing), at this gain. */
export type MusicSlotDef = { files: string[]; gain: number };

export type MusicDef = { fadeSeconds: number; duck: number; slots: Record<string, MusicSlotDef> };

export type SceneDef = { muffledHz: number; gain: number };

/** What a cue key maps to: sounds, or a deliberate silence. */
export type CueValue = readonly string[] | null;

export type SoundBank = {
  maxVoices: number;
  categories: Record<string, CategoryDef>;
  sounds: Record<string, SoundDef>;
  cues: Record<string, CueValue>;
  loops: Record<string, LoopDef>;
  space: SpaceDef;
  firefight: FirefightDef;
  explosions: ExplosionDef;
  music: MusicDef;
  menu: SceneDef;
};

/** The first cue key of `keys` (most specific first) the bank knows: its sounds, or none for
 * a deliberate silence or an unknown cue. */
export function resolveCue(bank: SoundBank, keys: readonly string[]): readonly string[] {
  for (const key of keys) {
    const value = bank.cues[key];
    if (value === null) return [];
    if (value !== undefined) return value;
  }
  return [];
}

/** Every file the bank plays: sounds, loops and music. */
export function bankFiles(bank: SoundBank): string[] {
  const files = new Set<string>();
  for (const s of Object.values(bank.sounds)) s.files.forEach((f) => files.add(f));
  for (const l of Object.values(bank.loops)) files.add(l.file);
  for (const slot of Object.values(bank.music.slots)) slot.files.forEach((f) => files.add(f));
  return [...files];
}

/** A bank problem, by where it is in the JSON. */
export class SoundsError extends Error {}

/**
 * Parses `content/sounds.json`. `available` lists the files under content/sounds/ (paths
 * like `shots/rifle-1.ogg`); a sound's `files` may be a list or one pattern with `*`
 * (`shots/rifle-*.ogg`: every variant there, so a recording dropped in as `rifle-5.ogg` is
 * used at once). Throws on the first problem, naming its field.
 */
export function parseSounds(json: unknown, available: readonly string[]): SoundBank {
  const root = obj(json, '');
  const categories = mapOf(root.categories, 'categories', (c, at) => {
    const o = obj(c, at);
    return {
      priority: num(o.priority, `${at}.priority`),
      voices: num(o.voices, `${at}.voices`),
      cooldownMs: num(o.cooldownMs ?? 0, `${at}.cooldownMs`),
      gain: num(o.gain ?? 1, `${at}.gain`),
      inMenus: oneOf(o.inMenus ?? 'muffled', ['muffled', 'silent', 'clear'] as const, `${at}.inMenus`),
      spatial: bool(o.spatial ?? false, `${at}.spatial`),
      ducks: bool(o.ducks ?? false, `${at}.ducks`),
    };
  });
  const category = (value: unknown, at: string) => {
    const name = str(value, at);
    if (!categories[name]) throw new SoundsError(`${at}: no category "${name}"`);
    return name;
  };
  const files = (value: unknown, at: string): string[] => {
    const list = typeof value === 'string' ? [value] : arr(value, at).map((f, i) => str(f, `${at}[${i}]`));
    const out = list.flatMap((f) => (f.includes('*') ? matching(f, available) : [f]));
    const missing = out.find((f) => !available.includes(f));
    if (missing) throw new SoundsError(`${at}: no file content/sounds/${missing}`);
    if (out.length === 0) throw new SoundsError(`${at}: no files match`);
    return out;
  };
  const sounds = mapOf(root.sounds, 'sounds', (s, at) => {
    const o = obj(s, at);
    const cat = category(o.category, `${at}.category`);
    return {
      category: cat,
      files: files(o.files, `${at}.files`),
      gain: num(o.gain ?? 1, `${at}.gain`),
      pitch: num(o.pitch ?? 0, `${at}.pitch`),
      rate: num(o.rate ?? 1, `${at}.rate`),
      spatial: bool(o.spatial ?? categories[cat]?.spatial ?? false, `${at}.spatial`),
      lead: o.lead === undefined ? undefined : num(o.lead, `${at}.lead`),
      delayMs: num(o.delayMs ?? 0, `${at}.delayMs`),
    };
  });
  const cues = mapOf(root.cues, 'cues', (c, at): CueValue => {
    if (c === null) return null;
    const list = typeof c === 'string' ? [c] : arr(c, at).map((s, i) => str(s, `${at}[${i}]`));
    const unknown = list.find((s) => !sounds[s]);
    if (unknown) throw new SoundsError(`${at}: no sound "${unknown}"`);
    return list;
  });
  const loops = mapOf(root.loops, 'loops', (l, at) => {
    const o = obj(l, at);
    const [file] = files(o.file, `${at}.file`);
    return { category: category(o.category, `${at}.category`), file: file ?? '', gain: num(o.gain ?? 1, `${at}.gain`), fadeSeconds: num(o.fadeSeconds ?? 1, `${at}.fadeSeconds`) };
  });
  const space = obj(root.space, 'space');
  const fire = obj(root.firefight, 'firefight');
  const blast = obj(root.explosions, 'explosions');
  const music = obj(root.music, 'music');
  const menu = obj(root.menu, 'menu');
  const firefight = {
    loop: str(fire.loop, 'firefight.loop'),
    individual: num(fire.individual, 'firefight.individual'),
    grid: num(fire.grid, 'firefight.grid'),
    shotsForHalf: num(fire.shotsForHalf, 'firefight.shotsForHalf'),
    smoothSeconds: num(fire.smoothSeconds, 'firefight.smoothSeconds'),
    enemyRate: num(fire.enemyRate ?? 1, 'firefight.enemyRate'),
  };
  if (!loops[firefight.loop]) throw new SoundsError(`firefight.loop: no loop "${firefight.loop}"`);
  return {
    maxVoices: num(root.maxVoices, 'maxVoices'),
    categories,
    sounds,
    cues,
    loops,
    space: {
      pan: num(space.pan, 'space.pan'),
      edgeGain: num(space.edgeGain, 'space.edgeGain'),
      offscreenFalloff: num(space.offscreenFalloff, 'space.offscreenFalloff'),
      offscreenFloor: num(space.offscreenFloor, 'space.offscreenFloor'),
      nearView: num(space.nearView, 'space.nearView'),
      farView: num(space.farView, 'space.farView'),
      zoomQuiet: num(space.zoomQuiet, 'space.zoomQuiet'),
      zoomMuffle: num(space.zoomMuffle, 'space.zoomMuffle'),
      distanceMuffle: num(space.distanceMuffle, 'space.distanceMuffle'),
      clearHz: num(space.clearHz, 'space.clearHz'),
      muffledHz: num(space.muffledHz, 'space.muffledHz'),
      audible: num(space.audible, 'space.audible'),
    },
    firefight,
    explosions: {
      radius: num(blast.radius, 'explosions.radius'),
      exponent: num(blast.exponent, 'explosions.exponent'),
      minRate: num(blast.minRate, 'explosions.minRate'),
      maxRate: num(blast.maxRate, 'explosions.maxRate'),
    },
    music: {
      fadeSeconds: num(music.fadeSeconds, 'music.fadeSeconds'),
      duck: num(music.duck, 'music.duck'),
      slots: mapOf(music.slots, 'music.slots', (t, at) => {
        const o = obj(t, at);
        return { files: files(o.files, `${at}.files`), gain: num(o.gain ?? 1, `${at}.gain`) };
      }),
    },
    menu: { muffledHz: num(menu.muffledHz, 'menu.muffledHz'), gain: num(menu.gain, 'menu.gain') },
  };
}

function matching(pattern: string, available: readonly string[]): string[] {
  const re = new RegExp(`^${pattern.split('*').map(escape).join('[^/]*')}$`);
  return available.filter((f) => re.test(f)).sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
}

function escape(s: string): string {
  return s.replace(/[.+?^${}()|[\]\\]/g, '\\$&');
}

function obj(v: unknown, at: string): Record<string, unknown> {
  if (typeof v !== 'object' || v === null || Array.isArray(v)) throw new SoundsError(`${at || 'sounds.json'}: expected an object`);
  return v as Record<string, unknown>;
}

function arr(v: unknown, at: string): unknown[] {
  if (!Array.isArray(v)) throw new SoundsError(`${at}: expected a list`);
  return v;
}

function str(v: unknown, at: string): string {
  if (typeof v !== 'string') throw new SoundsError(`${at}: expected a string`);
  return v;
}

function num(v: unknown, at: string): number {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new SoundsError(`${at}: expected a number`);
  return v;
}

function bool(v: unknown, at: string): boolean {
  if (typeof v !== 'boolean') throw new SoundsError(`${at}: expected true or false`);
  return v;
}

function oneOf<T extends string>(v: unknown, options: readonly T[], at: string): T {
  if (!options.includes(v as T)) throw new SoundsError(`${at}: expected one of ${options.join(', ')}`);
  return v as T;
}

function mapOf<T>(v: unknown, at: string, each: (value: unknown, at: string) => T): Record<string, T> {
  const o = obj(v, at);
  // `$comment` keys document the JSON.
  return Object.fromEntries(Object.entries(o).filter(([k]) => !k.startsWith('$')).map(([k, value]) => [k, each(value, `${at}.${k}`)]));
}
