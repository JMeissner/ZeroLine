"""Generates ZeroLine's placeholder sounds into content/sounds/ as OGG Vorbis.

    python tools/sounds/generate.py            # every sound
    python tools/sounds/generate.py shell mg   # only these recipes

Each recipe makes one sound and its variants (`name-1.ogg`, `name-2.ogg`, …, or `name.ogg`
for a single one) from a seed of its own name, so a run is repeatable. content/sounds.json
maps the game's cues onto these files: replace a file with a recording of the same name, or
point the JSON at a new file, and no code changes. See README.md.

A run with no names skips the sounds recordings.py cuts from recordings.
"""

from __future__ import annotations

import sys
import zlib
from pathlib import Path

import numpy as np
import soundfile as sf

import synth as s
from recordings import RECORDED

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "content" / "sounds"

# --- weapons ---------------------------------------------------------------------------------


def rifle(rng, i):
    return s.gunshot(rng, crack=1.0, body_hz=2200 + 200 * i, body_tau=0.045, thump_hz=110, thump=0.5, tail=0.7, wet=0.45)


def carbine(rng, i):
    return s.gunshot(rng, crack=0.8, body_hz=2700 + 150 * i, body_tau=0.033, thump_hz=135, thump=0.4, tail=0.5, wet=0.4)


def smg(rng, i):
    one = lambda r: s.gunshot(r, crack=0.4, body_hz=3200, body_tau=0.022, thump_hz=160, thump=0.35, tail=0.3, wet=0.3)
    return s.burst(rng, 3 + i % 2, 14, one)


def mg(rng, i):
    one = lambda r: s.gunshot(r, crack=0.9, body_hz=1900, body_tau=0.04, thump_hz=95, thump=0.6, tail=0.45, wet=0.35)
    return s.burst(rng, 5 + i, 12, one, jitter=0.04)


def at_launcher(rng, i):
    pop = s.gunshot(rng, crack=0.3, body_hz=900, body_tau=0.06, thump_hz=70, thump=0.9, tail=0.4, wet=0.3)
    d = 1.3
    n = s.samples(d)
    center = np.interp(np.linspace(0, 1, n), [0, 0.15, 1], [500, 2600 + 300 * i, 900])
    hiss = s.white(rng, d)
    whoosh = s.moving_lowpass(hiss, center) - s.moving_lowpass(hiss, center * 0.35)
    whoosh *= np.interp(np.linspace(0, 1, n), [0, 0.06, 0.3, 1], [0, 1, 0.7, 0])
    return s.mix((pop, 0.9), (s.normalize(whoosh, 0), 0.7), at=[0, 0.02])


def autocannon(rng, i):
    one = lambda r: s.gunshot(r, crack=0.6, body_hz=1000, body_tau=0.08, thump_hz=58, thump=1.0, tail=0.9, wet=0.4)
    return s.burst(rng, 3, 3.8 + 0.3 * i, one, jitter=0.03)


# --- blasts ----------------------------------------------------------------------------------


def shell(rng, i):
    return s.explosion(rng, seconds=2.2, size=1.0 + 0.08 * i, crack=0.6, debris=0.35)


def bomb(rng, i):
    return s.explosion(rng, seconds=3.4, size=1.6 + 0.1 * i, crack=0.5, debris=0.45)


def mine(rng, i):
    crack = s.highpass(s.white(rng, 0.01), 3000) * s.decay(0.01, 0.002, attack=0.0002)
    return s.mix((s.explosion(rng, seconds=1.4, size=0.7, crack=1.0, debris=0.12), 1.0), (crack, 0.8))


def demolition(rng, i):
    big = s.explosion(rng, seconds=4.0, size=2.2, crack=0.7, debris=0.6)
    rumble = s.lowpass(s.brown(rng, 5.0), 120) * s.adsr(5.0, 0.3, 1.0, 0.6, 3.0)
    return s.mix((big, 1.0), (s.normalize(rumble, 0), 0.6), at=[0, 0.1])


def metal_crunch(rng, seconds=0.9):
    partials = [313, 487, 791, 1129, 1680, 2470]
    ring = sum(s.tone(f * (1 + rng.normal(0, 0.02)), seconds) * rng.uniform(0.3, 1) for f in partials)
    ring *= s.decay(seconds, 0.18)
    grind = s.bandpass(s.white(rng, seconds), 800, 4000) * s.decay(seconds, 0.25)
    return s.normalize(s.drive(ring * 0.3 + grind, 2.0), 0)


def vehicle(rng, i):
    return s.mix((s.explosion(rng, seconds=2.0, size=1.1, crack=0.7, debris=0.5), 1.0), (metal_crunch(rng), 0.55), at=[0, 0.05])


def bridge_collapse(rng, i):
    d = 5.0
    n = s.samples(d)
    rumble = s.lowpass(s.brown(rng, d), 300) * s.adsr(d, 0.05, 0.8, 0.5, 3.0)
    creak = s.lowpass(s.tone(s.sweep(70, 40, d), d, "saw"), 600) * np.interp(np.linspace(0, 1, n), [0, 0.05, 0.25, 0.4], [0, 0.8, 0.5, 0])
    splash = np.zeros(n)
    for k in range(5):
        start = 1.0 + 0.35 * k + 0.2 * rng.random()
        burst = s.highpass(s.white(rng, 1.2), 900) * s.decay(1.2, 0.3, attack=0.02)
        splash = s.mix((splash, 1.0), (burst, 0.6 - 0.08 * k), at=[0, start])[:n]
    debris = s.explosion(rng, seconds=2.0, size=1.3, crack=0.2, debris=0.8)
    out = s.mix((s.normalize(rumble, 0), 0.9), (creak, 0.4), (s.lowpass(splash, 7000), 0.6), (debris, 0.6), at=[0, 0, 0, 0.6])
    return s.outdoors(out, rng, tail=1.0, wet=0.25, dark=1500)


def building_collapse(rng, i):
    d = 4.0
    rumble = s.lowpass(s.brown(rng, d), 400) * s.adsr(d, 0.05, 1.0, 0.5, 2.5)
    crumble = np.zeros(s.samples(d))
    for _ in range(160):
        at = int(len(crumble) * rng.random() ** 1.6 * 0.8)
        dur = 0.02 + 0.06 * rng.random()
        bit = s.bandpass(s.white(rng, dur), 300 + 2000 * rng.random(), 5000) * s.decay(dur, dur / 3)
        crumble[at : at + len(bit)] += bit[: len(crumble) - at] * rng.random()
    return s.outdoors(s.mix((s.normalize(rumble, 0), 1.0), (s.normalize(crumble, 0), 0.6)), rng, tail=0.8, wet=0.3, dark=2000)


# --- radio -----------------------------------------------------------------------------------


def broke(rng, i):
    return s.radio_call(rng, 4 + i % 2, pitch=135, urgency=0.9)


def rallied(rng, i):
    return np.concatenate([s.squelch(rng, 0.05, 0.6), np.zeros(s.samples(0.07)), s.squelch(rng, 0.05, 0.5)])


def lost(rng, i):
    """The line goes dead: a word cut short, then static that dies away."""
    word = s.radio_call(rng, 2, pitch=130, urgency=0.7)[: s.samples(0.32)]
    static = s.bandpass(s.white(rng, 0.45), 700, 2800, order=3) * s.decay(0.45, 0.12, attack=0.004)
    warble = 0.6 + 0.4 * np.sin(2 * np.pi * (9 + 4 * i) * s.t_axis(len(static)))
    return s.mix((word, 1.0), (s.drive(static * warble, 1.3), 0.35), at=[0, 0.3])


def arming_click(rng):
    a = s.resonator(s.highpass(s.white(rng, 0.03), 2000) * s.decay(0.03, 0.003), 3400, 12)
    b = s.resonator(s.highpass(s.white(rng, 0.04), 1500) * s.decay(0.04, 0.005), 2600, 10)
    return s.normalize(s.mix((a, 1.0), (b, 0.8), at=[0, 0.09]), 0)


def wired(rng, i):
    return np.concatenate([s.radio_call(rng, 3, pitch=115, urgency=0.1), np.zeros(s.samples(0.1)), arming_click(rng) * 0.8])


def beeps(count, hz=1000, each=0.07, gap=0.06):
    one = s.tone(hz, each, "square") * s.adsr(each, 0.003, 0.01, 0.8, 0.01)
    parts = []
    for _ in range(count):
        parts += [s.lowpass(one, 3000), np.zeros(s.samples(gap))]
    return np.concatenate(parts) * 0.4


def confirm(rng, i):
    return np.concatenate([s.radio_call(rng, 3, pitch=118, urgency=0.15), beeps(2, 1200)])


def recruited(rng, i):
    """A short blip: a squad reports in from the command post."""
    return np.concatenate([s.squelch(rng, 0.04, 0.35), beeps(1, 880, each=0.06), np.zeros(s.samples(0.03)), beeps(1, 1320, each=0.09)])


def intel(syllables, pitch, urgency, prefix=None):
    def recipe(rng, i):
        call = s.radio_call(rng, syllables, pitch=pitch, urgency=urgency, hiss=0.09)
        return call if prefix is None else np.concatenate([prefix(rng), np.zeros(s.samples(0.05)), call])

    return recipe


def engines(rng, i):
    d = 3.5
    n = s.samples(d)
    hum = sum(s.tone(f * (1 + 0.01 * np.sin(2 * np.pi * 0.3 * k * s.t_axis(n))), d, "saw") / (k + 1) for k, f in enumerate([38, 57, 76, 114]))
    rumble = s.lowpass(s.brown(rng, d), 200)
    out = s.lowpass(hum, 400) * 0.6 + s.normalize(rumble, 0) * 0.5
    return out * s.adsr(d, 1.0, 0.5, 0.8, 1.6)


# --- warnings and cues -------------------------------------------------------------------------


def whistle(rng, i):
    d = 2.4
    n = s.samples(d)
    f = s.sweep(1900 + 120 * i, 650, d) * (1 + 0.006 * np.sin(2 * np.pi * 7 * s.t_axis(n)))
    body = s.tone(f, d) + 0.3 * s.tone(f * 2.01, d)
    air = s.bandpass(s.white(rng, d), 800, 3000) * 0.25
    env = np.interp(np.linspace(0, 1, n), [0, 0.1, 0.97, 1], [0, 0.35, 1, 0]) ** 1.3
    return s.fade((body + air) * env, 0.01, 0.02)


def jet(rng, i):
    d = 5.0
    n = s.samples(d)
    x = np.linspace(0, 1, n)
    peak = 0.62 + 0.05 * i
    env = np.exp(-((x - peak) ** 2) / (2 * np.where(x < peak, 0.2, 0.09) ** 2))
    roar_src = s.white(rng, d)
    cutoff = 400 + 4500 * env
    roar = s.moving_lowpass(roar_src, cutoff) * env
    whine = s.tone(np.where(x < peak, 3200, 3200 - 1400 * np.clip((x - peak) * 6, 0, 1)), d) * env * 0.08
    rumble = s.lowpass(s.brown(rng, d), 150) * env
    return s.fade(s.normalize(roar, 0) + whine + s.normalize(rumble, 0) * 0.6, 0.1, 0.3)


def two_tones(f1, f2, each=0.22):
    def recipe(rng, i):
        parts = []
        for f in (f1, f2):
            t = s.tone(f, each, "square") * 0.5 + s.tone(f, each)
            parts.append(s.lowpass(t, 2500) * s.adsr(each, 0.01, 0.05, 0.7, 0.06))
        return np.concatenate(parts)

    return recipe


def siren(rng, i):
    d = 4.5
    n = s.samples(d)
    f = np.interp(np.linspace(0, 1, n), [0, 0.35, 0.65, 1], [280, 820, 820, 300])
    body = s.tone(f, d, "saw")
    body = s.lowpass(body, 2200)
    env = np.interp(np.linspace(0, 1, n), [0, 0.3, 0.75, 1], [0, 1, 1, 0])
    return s.outdoors(body * env, rng, tail=1.5, wet=0.5, dark=2500)


def horn(rng, i):
    d = 2.6
    body = s.lowpass(s.tone(233, d, "saw") + 0.8 * s.tone(294, d, "saw"), 1400) * s.adsr(d, 0.15, 0.2, 0.8, 0.8)
    return s.outdoors(body, rng, tail=1.8, wet=0.7, dark=1200)


def chord(freqs, d, shape="saw", cutoff=1800):
    return s.lowpass(sum(s.tone(f, d, shape) for f in freqs), cutoff) / len(freqs)


def won(rng, i):
    a = chord([261.6, 329.6, 392.0], 0.5) * s.adsr(0.5, 0.02, 0.1, 0.8, 0.1)
    b = chord([349.2, 440.0, 523.3], 1.6) * s.adsr(1.6, 0.02, 0.3, 0.6, 1.0)
    return s.outdoors(np.concatenate([a, b]), rng, tail=1.2, wet=0.4, dark=3000)


def lost_sting(rng, i):
    a = chord([220.0, 261.6, 329.6], 0.7, cutoff=1200) * s.adsr(0.7, 0.03, 0.2, 0.7, 0.2)
    b = chord([196.0, 233.1, 293.7], 2.0, cutoff=900) * s.adsr(2.0, 0.03, 0.5, 0.5, 1.2)
    return s.outdoors(np.concatenate([a, b]), rng, tail=1.5, wet=0.45, dark=2000)


# --- ui --------------------------------------------------------------------------------------


def click(rng, i):
    t = s.tone(1500 + 300 * i, 0.03) * s.decay(0.03, 0.004, attack=0.0003)
    n = s.highpass(s.white(rng, 0.01), 3000) * s.decay(0.01, 0.001)
    return s.mix((t, 0.8), (n, 0.3))


def thud(rng, i, hz=90, rustle=0.3, d=0.25):
    low = s.tone(s.sweep(hz * 1.5, hz, d), d) * s.decay(d, 0.05, attack=0.002)
    body = s.lowpass(s.white(rng, d), 700) * s.decay(d, 0.04, attack=0.002)
    grit = s.bandpass(s.white(rng, d), 1500, 6000) * s.decay(d, 0.06, attack=0.01)
    return s.mix((low, 1.0), (s.normalize(body, 0), 0.6), (s.normalize(grit, 0), rustle))


def place_squad(rng, i):
    return thud(rng, i, hz=110, rustle=0.15, d=0.2)


def place_structure(rng, i):
    return s.mix((thud(rng, i, hz=75, rustle=0.45, d=0.35), 1.0), (thud(rng, i, hz=85, rustle=0.3, d=0.3), 0.6), at=[0, 0.07])


def garrison(rng, i):
    knock = s.white(rng, 0.2) * s.decay(0.2, 0.02, attack=0.001)
    wood = s.resonator(knock, 190 + 20 * i, 8) + 0.6 * s.resonator(knock, 430, 10)
    return s.normalize(s.mix((wood, 1.0), (thud(rng, i, hz=80, rustle=0.1, d=0.2), 0.5)), 0)


def invalid(rng, i):
    one = s.lowpass(s.tone(150, 0.11, "square"), 1200) * s.adsr(0.11, 0.004, 0.02, 0.8, 0.02)
    return np.concatenate([one, np.zeros(s.samples(0.05)), one])


def refund(rng, i):
    return np.concatenate([click(rng, 0), np.zeros(s.samples(0.05)), click(rng, 1) * 0.8])


def supplies(rng, i):
    """A soft tick: kills paid."""
    return s.tone(1560, 0.05) * s.decay(0.05, 0.014, attack=0.001) * 0.6


def arm(rng, i):
    return s.mix((arming_click(rng), 0.6), (thud(rng, 0, hz=140, rustle=0.1, d=0.12), 0.4))


def cast(rng, i):
    return np.concatenate([s.squelch(rng, 0.05, 0.4), beeps(1, 1000, each=0.09)])


def speed(rng, i):
    return s.tone(s.sweep(700, 1000, 0.06), 0.06) * s.decay(0.06, 0.02, attack=0.002)


def pause(rng, i):
    return s.lowpass(s.tone(s.sweep(520, 330, 0.25), 0.25, "triangle"), 2000) * s.adsr(0.25, 0.005, 0.05, 0.6, 0.12)


def resume(rng, i):
    return s.lowpass(s.tone(s.sweep(330, 520, 0.25), 0.25, "triangle"), 2000) * s.adsr(0.25, 0.005, 0.05, 0.6, 0.12)


# --- loops -------------------------------------------------------------------------------------


def wind(rng, i):
    d = 16.0
    n = s.samples(d + 0.5)
    x = s.pink(rng, d + 0.5)
    lfo = 0.5 + 0.5 * np.sin(2 * np.pi * s.loop_freq(0.11, d) * s.t_axis(n))
    lfo2 = 0.5 + 0.5 * np.sin(2 * np.pi * s.loop_freq(0.27, d) * s.t_axis(n) + 1.3)
    gust = s.moving_lowpass(x, 250 + 900 * lfo * lfo2)
    return s.loop_seamless(gust * (0.6 + 0.4 * lfo), d)


def firefight(rng, i):
    """Distant fighting: scattered shots, bursts and thumps, wrapped so the loop is seamless."""
    d = 10.0
    out = np.zeros(s.samples(d))
    far = lambda r: s.lowpass(s.gunshot(r, crack=0.2, body_hz=1400, body_tau=0.04, thump=0.5, tail=0.9, wet=0.8), 2200)
    t = 0.0
    while t < d:
        kind = rng.random()
        if kind < 0.7:
            sound = far(rng) * rng.uniform(0.2, 0.7)
        elif kind < 0.93:
            sound = s.burst(rng, int(rng.integers(3, 8)), 11, far) * rng.uniform(0.2, 0.5)
        else:
            sound = s.lowpass(s.explosion(rng, seconds=1.6, size=1.2, debris=0), 600) * rng.uniform(0.3, 0.6)
        s.wrap_add(out, sound, s.samples(t))
        t += rng.exponential(1 / 9)
    bed = s.loop_seamless(s.lowpass(s.brown(rng, d + 0.5), 200), d) * 0.1
    return out + bed


def engine(rng, i):
    d = 4.0
    f0 = s.loop_freq(31, d)
    # Two periods, filtered, and the second kept: the filters have settled, so it loops.
    t = s.t_axis(s.samples(2 * d))
    hum = sum(s.tone(f0 * k, 2 * d, "saw") / k for k in range(1, 9))
    pulse = 0.75 + 0.25 * np.sin(2 * np.pi * s.loop_freq(f0 / 2, d) * t)
    body = s.second_half(s.lowpass(hum, 600) * pulse)
    noise = s.loop_seamless(s.lowpass(s.white(rng, d + 0.5), 500), d)
    return body + 0.3 * s.normalize(noise, 0)


def drone(rng, i):
    d = 4.0
    f0 = s.loop_freq(190, d)
    t = s.t_axis(s.samples(2 * d))
    wobble = 1 + 0.01 * np.sin(2 * np.pi * s.loop_freq(1.5, d) * t)
    buzz = sum(s.tone(f0 * k * wobble, 2 * d, "saw") / k for k in (1, 2, 3, 4))
    flutter = 0.8 + 0.2 * np.sin(2 * np.pi * s.loop_freq(23, d) * t)
    return s.second_half(s.bandpass(buzz, 150, 3500) * flutter)


# --- music placeholders --------------------------------------------------------------------------


def pad(rng, notes, d, cutoff, lfo_hz):
    """A slow stereo pad: detuned saws per note, a breathing filter, whole cycles in `d`
    (made over two periods and the second kept, so the filter has settled at the seam)."""
    t = s.t_axis(s.samples(2 * d))
    sides = []
    for spread in (-1, 1):
        # A random phase per voice, so the saws never all wrap on the same sample (a click).
        voices = sum(
            s.tone(s.loop_freq(f * (1 + spread * 0.003), d), 2 * d, "saw", phase=rng.uniform(0, 2 * np.pi))
            + s.tone(s.loop_freq(f * (1 - spread * 0.002), d), 2 * d, "saw", phase=rng.uniform(0, 2 * np.pi))
            for f in notes
        )
        breath = cutoff * (0.6 + 0.4 * np.sin(2 * np.pi * s.loop_freq(lfo_hz, d) * t + spread))
        sides.append(s.second_half(s.moving_lowpass(voices / len(notes), breath)))
    return np.stack(sides, axis=1)


def music_menu(rng, i):
    d = 32.0
    a = pad(rng, [110.0, 164.8, 261.6], d, 900, 1 / 16)
    b = pad(rng, [98.0, 146.8, 233.1], d, 700, 1 / 8)
    swap = 0.5 + 0.5 * np.sin(2 * np.pi * s.t_axis(len(a)) / d)[:, None]
    return a * swap + b * (1 - swap)


def music_battle(rng, i):
    d = 32.0
    body = pad(rng, [55.0, 82.4, 130.8], d, 600, 1 / 4)
    pulse = np.zeros(s.samples(d))
    for beat in range(16):
        hit = s.lowpass(s.tone(s.sweep(90, 45, 0.6), 0.6) + 0.3 * s.white(rng, 0.6), 300) * s.decay(0.6, 0.12, attack=0.003)
        s.wrap_add(pulse, hit * (1.0 if beat % 4 == 0 else 0.55), s.samples(beat * 2.0))
    return body + np.stack([pulse, pulse], axis=1) * 0.5


# --- the list --------------------------------------------------------------------------------------

# name: (folder, variants, recipe)
RECIPES = {
    "rifle": ("shots", 4, rifle),
    "carbine": ("shots", 4, carbine),
    "smg": ("shots", 3, smg),
    "mg": ("shots", 3, mg),
    "at-launcher": ("shots", 3, at_launcher),
    "autocannon": ("shots", 3, autocannon),
    "shell": ("blasts", 4, shell),
    "bomb": ("blasts", 3, bomb),
    "mine": ("blasts", 4, mine),
    "demolition": ("blasts", 2, demolition),
    "vehicle": ("blasts", 2, vehicle),
    "bridge-collapse": ("blasts", 1, bridge_collapse),
    "building-collapse": ("blasts", 2, building_collapse),
    "broke": ("radio", 3, broke),
    "rallied": ("radio", 2, rallied),
    "lost": ("radio", 2, lost),
    "wired": ("radio", 1, wired),
    "confirm": ("radio", 2, confirm),
    "recruited": ("radio", 1, recruited),
    "intel-probing": ("radio", 1, intel(4, 110, 0.1)),
    "intel-massing": ("radio", 1, intel(7, 120, 0.5)),
    "intel-attacking": ("radio", 1, intel(5, 125, 0.8, prefix=lambda r: beeps(3, 900))),
    "intel-reserve": ("radio", 1, intel(6, 115, 0.3)),
    "intel-regrouping": ("radio", 1, intel(4, 100, 0.0)),
    "engines": ("cues", 1, engines),
    "whistle": ("cues", 3, whistle),
    "jet": ("cues", 2, jet),
    "sector-lost": ("cues", 1, two_tones(659.3, 493.9)),
    "sector-won": ("cues", 1, two_tones(523.3, 784.0)),
    "siren": ("cues", 1, siren),
    "horn": ("cues", 1, horn),
    "won": ("cues", 1, won),
    "lost-mission": ("cues", 1, lost_sting),
    "click": ("ui", 2, click),
    "place-squad": ("ui", 2, place_squad),
    "place-structure": ("ui", 2, place_structure),
    "garrison": ("ui", 2, garrison),
    "invalid": ("ui", 1, invalid),
    "refund": ("ui", 1, refund),
    "supplies": ("ui", 1, supplies),
    "arm": ("ui", 1, arm),
    "cast": ("ui", 1, cast),
    "speed": ("ui", 1, speed),
    "pause": ("ui", 1, pause),
    "resume": ("ui", 1, resume),
    "wind": ("loops", 1, wind),
    "firefight": ("loops", 1, firefight),
    "engine": ("loops", 1, engine),
    "drone": ("loops", 1, drone),
    "menu": ("music", 1, music_menu),
    "battle": ("music", 1, music_battle),
}

# Loops and music are cut to length by their recipes: no fade that would click at the seam.
SEAMLESS = {"loops", "music"}


def write(path: Path, data: np.ndarray, seamless: bool) -> None:
    data = data if seamless else s.fade(data, 0.001, 0.02)
    data = s.normalize(data, -1.0).astype(np.float32)
    path.parent.mkdir(parents=True, exist_ok=True)
    channels = 1 if data.ndim == 1 else data.shape[1]
    # In blocks: libsndfile's Vorbis encoder overflows the stack on one long write (Windows).
    with sf.SoundFile(path, "w", s.SR, channels, format="OGG", subtype="VORBIS", compression_level=0.6) as f:
        for i in range(0, len(data), 4096):
            f.write(data[i : i + 4096])


def main(names: list[str]) -> None:
    unknown = [n for n in names if n not in RECIPES]
    if unknown:
        sys.exit(f"unknown recipes: {', '.join(unknown)} (have: {', '.join(RECIPES)})")
    for name in names or list(RECIPES):
        folder, variants, recipe = RECIPES[name]
        if not names and f"{folder}/{name}" in RECORDED:
            print(f"{folder}/{name}: recorded (recordings.py), skipped; name it to make the placeholder")
            continue
        for i in range(variants):
            rng = np.random.default_rng(zlib.crc32(f"{name}:{i}".encode()))
            file = f"{name}.ogg" if variants == 1 else f"{name}-{i + 1}.ogg"
            path = OUT / folder / file
            write(path, recipe(rng, i), folder in SEAMLESS)
            print(f"{path.relative_to(ROOT).as_posix()}  {sf.info(path).duration:.2f} s")


if __name__ == "__main__":
    main(sys.argv[1:])
