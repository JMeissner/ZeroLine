"""Cuts the recorded sound effects into the game's files.

    python tools/sounds/recordings.py                    # from "raw sounds/sfx" into content/sounds/
    python tools/sounds/recordings.py path/to/sfx        # another folder of the same files
    python tools/sounds/recordings.py --only shots/mg    # only outputs starting with these

`CUTS` lists every output: which recording, which seconds of it, and how it ends. Each cut is
made mono at 44.1 kHz, cleaned of rumble below 30 Hz, trimmed to its first transient, faded,
brought to the same loudness (LOUDNESS, the loudest 400 ms in LUFS) and kept under −1 dBFS by
a limiter. Loops are folded into a seamless crossfade first. The firefight loop is built from
the shot cuts (distant, filtered, scattered), like generate.py's.

A run writes the same files each time. generate.py skips every file listed here.
"""

from __future__ import annotations

import re
import sys
import zlib
from dataclasses import dataclass
from math import gcd
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.ndimage import minimum_filter1d, uniform_filter1d
from scipy.signal import butter, lfilter, resample_poly, sosfilt

import synth as s

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "content" / "sounds"
RAW = ROOT / "raw sounds" / "sfx"

LOUDNESS = -16.0  # LUFS, the loudest 400 ms of each file
CEILING = -1.0  # dBFS


@dataclass(frozen=True)
class Cut:
    out: str  # path under content/sounds/, without .ogg
    src: str  # recording, without .mp3
    start: float  # seconds into it
    end: float
    fade_out: float = 0.05  # seconds; a cut through sound gets a longer one
    trim: bool = True  # start at the first transient (one-shots)
    loop: float = 0.0  # >0: a seamless loop with this crossfade (seconds)
    repeat: float = 0.0  # >0: loop the cut to this length, then fade in and out (a swell)


CUTS: list[Cut] = [
    # Rifle and carbine: rifle_singles_01 is two shots, each repeated four times; the heavier,
    # longer one is the rifle. The game's pitch spread makes the rest of the variety.
    Cut("shots/rifle-1", "rifle_singles_01", 0.05, 1.33),
    Cut("shots/rifle-2", "rifle_single_03", 0.30, 1.87),
    Cut("shots/carbine-1", "rifle_singles_01", 1.33, 2.15),
    Cut("shots/carbine-2", "rifle_single_02", 0.0, 1.01),
    Cut("shots/smg-1", "smg_01", 0.50, 2.55),
    Cut("shots/smg-2", "smg_01", 2.55, 4.00),
    Cut("shots/smg-3", "smg_01", 4.00, 5.60),
    Cut("shots/smg-4", "smg_02", 0.0, 1.75),
    Cut("shots/smg-5", "smg_03", 0.0, 1.44, fade_out=0.15),
    Cut("shots/smg-6", "smg_04", 0.20, 2.30),
    Cut("shots/mg-1", "mg_01", 0.0, 2.60),
    Cut("shots/mg-2", "mg_02", 0.0, 1.63, fade_out=0.15),
    Cut("shots/mg-3", "mg_03", 0.0, 2.60),
    Cut("shots/mg-4", "mg_04", 0.0, 2.10),
    Cut("shots/mg-5", "mg_05", 0.10, 1.06, fade_out=0.12),
    Cut("shots/mg-6", "mg_05", 1.06, 2.06, fade_out=0.25),
    # The launcher: the launch and a second of the motor, not the whole flight.
    Cut("shots/at-launcher-1", "at_launcher_01", 0.55, 2.10, fade_out=0.7),
    Cut("shots/at-launcher-2", "at_launcher_01", 7.25, 8.80, fade_out=0.7),
    Cut("shots/at-launcher-3", "at_launcher_01", 19.15, 20.70, fade_out=0.7),
    # autocannon_01 is one burst twice; the second has its tail.
    Cut("shots/autocannon-1", "autocannon_01", 0.80, 3.20),
    Cut("shots/autocannon-2", "autocannon_02", 0.50, 2.50, fade_out=0.1),
    Cut("shots/autocannon-3", "autocannon_02", 4.90, 6.20, fade_out=0.1),
    Cut("shots/autocannon-4", "autocannon_02", 7.45, 9.20, fade_out=0.1),
    Cut("shots/autocannon-5", "autocannon_02", 16.70, 18.70, fade_out=0.1),
    # Six explosions across five sounds; each is also pitched by its blast's radius in the game.
    Cut("blasts/shell-1", "explosion_01", 0.0, 2.16),
    Cut("blasts/shell-2", "explosion_03", 0.0, 1.88),
    Cut("blasts/shell-3", "explosion_04", 0.0, 0.89),
    Cut("blasts/shell-4", "explosion_06", 0.0, 4.20, fade_out=0.3),
    Cut("blasts/bomb-1", "explosion_02", 0.0, 6.00, fade_out=0.8),
    Cut("blasts/bomb-2", "explosion_05", 0.40, 5.40, fade_out=0.5),
    Cut("blasts/bomb-3", "explosion_06", 0.0, 4.20, fade_out=0.3),
    Cut("blasts/mine-1", "explosion_03", 0.0, 1.88),
    Cut("blasts/mine-2", "explosion_04", 0.0, 0.89),
    Cut("blasts/vehicle-1", "explosion_01", 0.0, 2.16),
    Cut("blasts/vehicle-2", "explosion_06", 0.0, 4.20, fade_out=0.3),
    Cut("blasts/demolition-1", "explosion_02", 0.0, 6.86, fade_out=1.5),
    Cut("blasts/demolition-2", "explosion_05", 0.40, 5.40, fade_out=0.5),
    Cut("blasts/bridge-collapse", "bridge_collapse", 0.0, 7.03, fade_out=0.6),
    Cut("blasts/building-collapse-1", "house_collapse_01", 0.0, 7.11, fade_out=0.5),
    Cut("blasts/building-collapse-2", "house_collapse_02", 0.0, 6.14, fade_out=0.6),
    # Whistles end at the impact (the sound's `lead` in sounds.json is their length).
    Cut("cues/whistle-1", "mortar_whistle_01", 0.0, 1.96, fade_out=0.04),
    Cut("cues/whistle-2", "mortar_whistle_02", 0.0, 1.65, fade_out=0.04),
    Cut("cues/whistle-3", "mortar_whistle_03", 0.0, 1.72, fade_out=0.04),
    Cut("cues/whistle-4", "mortar_whistle_04", 0.0, 1.72, fade_out=0.04),
    # Armor massing: the diesel swells and fades.
    Cut("cues/engines", "engine_02", 0.05, 1.90, fade_out=1.4, trim=False, repeat=3.5),
    Cut("loops/engine", "engine_01", 0.10, 2.42, trim=False, loop=0.3),
    Cut("loops/drone", "fpv_drone", 0.50, 3.55, trim=False, loop=0.5),
]

# The firefight loop's shots: cuts above, by output name.
FIREFIGHT_SHOTS = ["rifle", "carbine", "smg", "mg"]
FIREFIGHT_THUMPS = ["blasts/shell-1", "blasts/shell-2", "blasts/shell-3"]
FIREFIGHT = "loops/firefight"

# The sounds recorded here, as folder/name without the variant number: generate.py skips them.
RECORDED = {re.sub(r"-\d+$", "", c.out) for c in CUTS} | {FIREFIGHT}


# --- loudness ----------------------------------------------------------------------------------


def _biquad_k(sr: int) -> tuple[tuple[np.ndarray, np.ndarray], tuple[np.ndarray, np.ndarray]]:
    """ITU-R BS.1770's K-weighting at any rate: a high shelf (+4 dB above ~1.7 kHz) and a
    high-pass at ~38 Hz."""
    g, q, fc = 4.0, 1 / np.sqrt(2), 1681.974450955533
    a = 10 ** (g / 40)
    w0 = 2 * np.pi * fc / sr
    al = np.sin(w0) / (2 * q)
    c = np.cos(w0)
    shelf = (
        np.array([a * ((a + 1) + (a - 1) * c + 2 * np.sqrt(a) * al), -2 * a * ((a - 1) + (a + 1) * c), a * ((a + 1) + (a - 1) * c - 2 * np.sqrt(a) * al)]),
        np.array([(a + 1) - (a - 1) * c + 2 * np.sqrt(a) * al, 2 * ((a - 1) - (a + 1) * c), (a + 1) - (a - 1) * c - 2 * np.sqrt(a) * al]),
    )
    q, fc = 0.5003270373238773, 38.13547087602444
    w0 = 2 * np.pi * fc / sr
    al = np.sin(w0) / (2 * q)
    c = np.cos(w0)
    hp = (np.array([(1 + c) / 2, -(1 + c), (1 + c) / 2]), np.array([1 + al, -2 * c, 1 - al]))
    return shelf, hp


def loudness(x: np.ndarray, sr: int = s.SR) -> float:
    """The loudest 400 ms (momentary loudness, 100 ms steps), in LUFS."""
    shelf, hp = _biquad_k(sr)
    y = lfilter(*hp, lfilter(*shelf, x))
    win, hop = int(0.4 * sr), int(0.1 * sr)
    y = np.concatenate([y, np.zeros(win)])
    power = uniform_filter1d(y * y, win, origin=-(win // 2))[: max(1, len(y) - win) : hop]
    return float(-0.691 + 10 * np.log10(power.max() + 1e-12))


def limit(x: np.ndarray, ceiling_db: float = CEILING, look: float = 0.002, release: float = 0.015) -> np.ndarray:
    """A look-ahead peak limiter: the gain falls before a peak and recovers over `release`, fast
    enough to shave a shot's crack without pulling down the rest of a burst."""
    ceil = 10 ** (ceiling_db / 20)
    need = np.minimum(1.0, ceil / (np.abs(x) + 1e-12))
    if need.min() >= 1.0:
        return x
    la = max(1, int(look * s.SR))
    g = minimum_filter1d(need, 2 * la + 1)
    k = 1 - np.exp(-1 / (release * s.SR))
    out = np.empty_like(g)
    level = 1.0
    for i, v in enumerate(g):  # instant attack (the look-ahead covers it), slow release
        level = v if v < level else level + (1 - level) * k
        out[i] = min(level, v)
    g = uniform_filter1d(out, la)
    return np.clip(x * g, -ceil, ceil)


def level(x: np.ndarray) -> np.ndarray:
    """To LOUDNESS under CEILING: limiting takes a little loudness, so gain and limit again."""
    y = x
    for _ in range(4):
        y = limit(y * 10 ** ((LOUDNESS - loudness(y)) / 20))
        if abs(loudness(y) - LOUDNESS) < 0.2:
            break
    return y


# --- cutting -----------------------------------------------------------------------------------

_cache: dict[tuple[str, str], np.ndarray] = {}


def read(raw: Path, name: str) -> np.ndarray:
    """A recording, mono at 44.1 kHz, without rumble below 30 Hz."""
    key = (str(raw), name)
    if key not in _cache:
        x, sr = sf.read(raw / f"{name}.mp3", always_2d=True)
        m = x.mean(axis=1)
        if sr != s.SR:
            d = gcd(s.SR, sr)
            m = resample_poly(m, s.SR // d, sr // d)
        _cache[key] = sosfilt(butter(2, 30, "highpass", fs=s.SR, output="sos"), m)
    return _cache[key]


def onset(x: np.ndarray, below_peak_db: float = 30.0, pre: float = 0.004) -> int:
    """The first sample within `below_peak_db` of the peak, less a few ms."""
    hit = np.flatnonzero(np.abs(x) > np.abs(x).max() * 10 ** (-below_peak_db / 20))
    return max(0, int(hit[0]) - int(pre * s.SR)) if len(hit) else 0


def tail(x: np.ndarray, below_peak_db: float = 60.0) -> int:
    """The end of the last sound within `below_peak_db` of the peak."""
    hit = np.flatnonzero(np.abs(x) > np.abs(x).max() * 10 ** (-below_peak_db / 20))
    return int(hit[-1]) + 1 if len(hit) else len(x)


def cut(raw: Path, c: Cut) -> np.ndarray:
    x = read(raw, c.src)
    x = x[int(c.start * s.SR) : int(c.end * s.SR)].copy()
    if c.loop:
        return s.loop_seamless(x, len(x) / s.SR - c.loop, c.loop)
    if c.repeat:
        body = s.loop_seamless(x, len(x) / s.SR - 0.3, 0.3)
        x = np.tile(body, int(np.ceil(c.repeat * s.SR / len(body))))[: int(c.repeat * s.SR)]
        return s.fade(x, 1.0, c.fade_out)
    if c.trim:
        x = x[onset(x) :]
    x = x[: tail(x)]
    return s.fade(x, 0.002, min(c.fade_out, len(x) / s.SR / 3))


def firefight(shots: dict[str, np.ndarray]) -> np.ndarray:
    """Distant fighting from the recorded shots: scattered reports and bursts, a few far
    thumps, low-passed for distance and wrapped so the loop is seamless."""
    rng = np.random.default_rng(zlib.crc32(FIREFIGHT.encode()))
    d = 10.0
    out = np.zeros(s.samples(d))
    guns = [v for k, v in shots.items() if any(k.startswith(f"shots/{g}-") for g in FIREFIGHT_SHOTS)]
    thumps = [shots[k] for k in FIREFIGHT_THUMPS]
    far = lambda x, hz: s.lowpass(x, hz)
    t = 0.0
    while t < d:
        if rng.random() < 0.94:
            sound = far(guns[int(rng.integers(len(guns)))], rng.uniform(1600, 2600)) * rng.uniform(0.1, 0.45)
        else:
            sound = far(thumps[int(rng.integers(len(thumps)))], 500) * rng.uniform(0.3, 0.6)
        s.wrap_add(out, sound, s.samples(t))
        t += rng.exponential(1 / 4)
    bed = s.loop_seamless(s.lowpass(s.brown(rng, d + 0.5), 200), d) * 0.03
    return out + bed


# --- writing -----------------------------------------------------------------------------------


def write(path: Path, x: np.ndarray) -> None:
    x = x.astype(np.float32)
    path.parent.mkdir(parents=True, exist_ok=True)
    # In blocks: libsndfile's Vorbis encoder overflows the stack on one long write (Windows).
    with sf.SoundFile(path, "w", s.SR, 1, format="OGG", subtype="VORBIS", compression_level=0.6) as f:
        for i in range(0, len(x), 4096):
            f.write(x[i : i + 4096])


def main(args: list[str]) -> None:
    only: list[str] = []
    if "--only" in args:
        i = args.index("--only")
        only, args = args[i + 1 :], args[:i]
    raw = Path(args[0]) if args else RAW
    if not raw.is_dir():
        sys.exit(f"no recordings in {raw}")
    wanted = lambda out: not only or any(out.startswith(o) for o in only)
    cuts: dict[str, np.ndarray] = {}
    for c in CUTS:
        cuts[c.out] = level(cut(raw, c))
        if wanted(c.out):
            path = OUT / f"{c.out}.ogg"
            write(path, cuts[c.out])
            print(f"{path.relative_to(ROOT).as_posix():42s} {sf.info(path).duration:5.2f} s  {c.src} {c.start:.2f}-{c.end:.2f}")
    if wanted(FIREFIGHT):
        path = OUT / f"{FIREFIGHT}.ogg"
        write(path, level(firefight(cuts)))
        print(f"{path.relative_to(ROOT).as_posix():42s} {sf.info(path).duration:5.2f} s  from the shots")


if __name__ == "__main__":
    main(sys.argv[1:])
