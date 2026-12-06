"""Small DSP kit for the generated placeholder sounds: noise, envelopes, filters, tones,
layering, an outdoor tail, seamless loops and a radio voice made of filtered noise.

Every function takes and returns float64 numpy arrays at `SR`. Randomness comes from the
`numpy.random.Generator` passed in, so a sound is the same on every run.
"""

from __future__ import annotations

import numpy as np
from scipy import signal

SR = 44100


def samples(seconds: float) -> int:
    return max(1, int(round(seconds * SR)))


def t_axis(n: int) -> np.ndarray:
    return np.arange(n) / SR


# --- sources -------------------------------------------------------------------------------


def white(rng: np.random.Generator, seconds: float) -> np.ndarray:
    return rng.standard_normal(samples(seconds))


def brown(rng: np.random.Generator, seconds: float) -> np.ndarray:
    """Red noise: a leaky integral of white noise, high-passed so it doesn't drift."""
    x = signal.lfilter([1.0], [1.0, -0.995], white(rng, seconds))
    x = highpass(x, 20)
    return x / (np.max(np.abs(x)) + 1e-9)


def pink(rng: np.random.Generator, seconds: float) -> np.ndarray:
    """Pink-ish noise (Paul Kellet's economy filter)."""
    b = [0.049922035, -0.095993537, 0.050612699, -0.004408786]
    a = [1, -2.494956002, 2.017265875, -0.522189400]
    x = signal.lfilter(b, a, white(rng, seconds))
    return x / (np.max(np.abs(x)) + 1e-9)


def tone(freq, seconds: float, shape: str = "sine", phase: float = 0.0) -> np.ndarray:
    """A tone whose frequency may be a number or an array (a sweep) of the same length."""
    n = samples(seconds)
    f = np.broadcast_to(np.asarray(freq, dtype=float), (n,))
    ph = 2 * np.pi * np.cumsum(f) / SR + phase
    if shape == "sine":
        return np.sin(ph)
    if shape == "saw":
        return 2 * ((ph / (2 * np.pi)) % 1.0) - 1
    if shape == "square":
        return np.sign(np.sin(ph))
    if shape == "triangle":
        return 2 * np.abs(2 * ((ph / (2 * np.pi)) % 1.0) - 1) - 1
    raise ValueError(shape)


def sweep(start: float, end: float, seconds: float, curve: str = "exp") -> np.ndarray:
    n = samples(seconds)
    if curve == "exp":
        return start * (end / start) ** np.linspace(0, 1, n)
    return np.linspace(start, end, n)


# --- envelopes -----------------------------------------------------------------------------


def decay(seconds: float, tau: float, attack: float = 0.001) -> np.ndarray:
    """Fast attack, exponential decay with time constant `tau` (s)."""
    t = t_axis(samples(seconds))
    env = np.exp(-t / tau)
    a = samples(attack)
    env[:a] *= np.linspace(0, 1, a)
    return env


def adsr(seconds: float, a: float, d: float, s: float, r: float) -> np.ndarray:
    n = samples(seconds)
    na, nd, nr = samples(a), samples(d), samples(r)
    ns = max(0, n - na - nd - nr)
    env = np.concatenate([np.linspace(0, 1, na), np.linspace(1, s, nd), np.full(ns, s), np.linspace(s, 0, nr)])
    return fit(env, n)


def fade(x: np.ndarray, fade_in: float = 0.002, fade_out: float = 0.01) -> np.ndarray:
    y = x.copy()
    a, b = min(samples(fade_in), len(y)), min(samples(fade_out), len(y))
    y[:a] *= np.linspace(0, 1, a)
    y[len(y) - b :] *= np.linspace(1, 0, b)
    return y


def fit(x: np.ndarray, n: int) -> np.ndarray:
    """Cut or zero-pad to `n` samples."""
    return x[:n] if len(x) >= n else np.concatenate([x, np.zeros(n - len(x))])


# --- filters -------------------------------------------------------------------------------


def _sos(kind: str, freq, order: int = 2):
    return signal.butter(order, freq, btype=kind, fs=SR, output="sos")


def lowpass(x: np.ndarray, hz: float, order: int = 2) -> np.ndarray:
    return signal.sosfilt(_sos("lowpass", min(hz, SR / 2 - 100), order), x)


def highpass(x: np.ndarray, hz: float, order: int = 2) -> np.ndarray:
    return signal.sosfilt(_sos("highpass", hz, order), x)


def bandpass(x: np.ndarray, lo: float, hi: float, order: int = 2) -> np.ndarray:
    return signal.sosfilt(_sos("bandpass", [lo, min(hi, SR / 2 - 100)], order), x)


def resonator(x: np.ndarray, hz: float, q: float) -> np.ndarray:
    b, a = signal.iirpeak(hz, q, fs=SR)
    return signal.lfilter(b, a, x)


def moving_lowpass(x: np.ndarray, cutoff: np.ndarray, block: int = 256) -> np.ndarray:
    """A one-pole low-pass whose cutoff (Hz, one value per sample) changes over time."""
    y = np.zeros_like(x)
    state = 0.0
    for i in range(0, len(x), block):
        c = float(np.mean(cutoff[i : i + block]))
        k = 1 - np.exp(-2 * np.pi * c / SR)
        seg, zi = signal.lfilter([k], [1, -(1 - k)], x[i : i + block], zi=[state * (1 - k)])
        y[i : i + block] = seg
        state = seg[-1] if len(seg) else state
    return y


# --- shaping and space ----------------------------------------------------------------------


def drive(x: np.ndarray, amount: float) -> np.ndarray:
    return np.tanh(x * amount) / np.tanh(amount)


def normalize(x: np.ndarray, peak_db: float = -1.0) -> np.ndarray:
    peak = np.max(np.abs(x)) + 1e-12
    return x * (10 ** (peak_db / 20) / peak)


def mix(*layers: tuple[np.ndarray, float], at: list[float] | None = None) -> np.ndarray:
    """Sums `(signal, gain)` layers, each starting at `at[i]` seconds (default 0)."""
    starts = [samples(s) if s else 0 for s in (at or [0.0] * len(layers))]
    n = max(s + len(x) for (x, _), s in zip(layers, starts))
    out = np.zeros(n)
    for (x, g), s in zip(layers, starts):
        out[s : s + len(x)] += x * g
    return out


def outdoors(x: np.ndarray, rng: np.random.Generator, tail: float = 0.6, wet: float = 0.35, dark: float = 3000) -> np.ndarray:
    """An open-air tail: a short, dark, decaying noise burst convolved in, plus a slap echo."""
    ir = white(rng, tail) * decay(tail, tail / 5)
    ir = lowpass(ir, dark)
    ir /= np.sqrt(np.sum(ir**2)) + 1e-9
    wet_sig = signal.fftconvolve(x, ir)[: len(x) + samples(tail)]
    dry = fit(x, len(wet_sig))
    echo = np.zeros_like(wet_sig)
    d = samples(0.11 + rng.random() * 0.08)
    echo[d:] = lowpass(dry, 1800)[: len(echo) - d] * 0.18
    return dry + wet * wet_sig + echo


def loop_seamless(x: np.ndarray, seconds: float, overlap: float = 0.5) -> np.ndarray:
    """Takes `seconds + overlap` of material and folds the overlap into the start with an
    equal-power crossfade, so the result loops without a click."""
    n, o = samples(seconds), samples(overlap)
    x = fit(x, n + o)
    head, body, tail = x[:o], x[:n].copy(), x[n : n + o]
    ramp = np.linspace(0, np.pi / 2, o)
    body[:o] = head * np.sin(ramp) + tail * np.cos(ramp)
    return body


def wrap_add(out: np.ndarray, x: np.ndarray, start: int) -> None:
    """Adds `x` into the loop `out` at `start`, wrapping past the end (for seamless loops of
    scattered events)."""
    n = len(out)
    for i in range(0, len(x), n):
        part = x[i : i + n]
        s = (start + i) % n
        first = min(len(part), n - s)
        out[s : s + first] += part[:first]
        if first < len(part):
            out[: len(part) - first] += part[first:]


def loop_freq(f: float, seconds: float) -> float:
    """The nearest frequency with a whole number of cycles in a loop of `seconds`."""
    return max(1, round(f * seconds)) / seconds


# --- radio -----------------------------------------------------------------------------------


def crush(x: np.ndarray, hold: int = 5, bits: int = 5) -> np.ndarray:
    """A cheap codec: every `hold`-th sample held (aliasing grit) and `bits` of resolution."""
    held = np.repeat(x[::hold], hold)[: len(x)]
    steps = 2 ** (bits - 1)
    return np.round(held * steps) / steps


def flutter(rng: np.random.Generator, n: int, depth: float = 0.35, hz: float = 7.0, dropouts: float = 1.5) -> np.ndarray:
    """A weak signal's gain: a random wobble around `hz` and a few short dropouts per second."""
    wobble = lowpass(rng.normal(0, 1, n), hz)
    wobble = 1 - depth * (0.5 + 0.5 * np.tanh(3 * wobble / (np.std(wobble) + 1e-12)))
    gate = np.ones(n)
    for _ in range(rng.poisson(dropouts * n / SR)):
        start, length = int(rng.integers(n)), samples(0.015 + 0.05 * rng.random())
        gate[start : start + length] = 0.08
    return wobble * lowpass(gate, 120)


def radio_band(x: np.ndarray, rng: np.random.Generator, hiss: float = 0.12, grit: float = 7.0) -> np.ndarray:
    """Through a battered handset: clipped hard, crushed, squeezed to 500–2400 Hz, wobbling,
    dropping out, under hiss."""
    y = bandpass(x, 300, 3200, order=2)
    y = drive(normalize(y, 0), grit)
    y = crush(y, hold=5, bits=5)
    y = bandpass(y, 500, 2400, order=4)
    y = normalize(y, 0) * flutter(rng, len(y))
    noise = bandpass(white(rng, len(y) / SR), 900, 3800, order=3) * hiss
    return drive(y + fit(noise, len(y)), 2.0)


def squelch(rng: np.random.Generator, seconds: float = 0.12, level: float = 1.0) -> np.ndarray:
    """The burst of static when a handset keys up or drops."""
    n = white(rng, seconds)
    n = bandpass(n, 900, 3500, order=3) * decay(seconds, seconds / 2.5, attack=0.003)
    click = np.zeros(samples(seconds))
    click[:40] = np.linspace(1, 0, 40)
    return normalize(n + click * 0.4, -3) * level


# Rough vowel formants (Hz): the "voice" walks between them, one per syllable.
_FORMANTS = [(730, 1090, 2440), (530, 1840, 2480), (270, 2290, 3010), (570, 840, 2410), (300, 870, 2240), (660, 1720, 2410)]


def garble(rng: np.random.Generator, syllables: int, pitch: float = 120, rate: float = 7.0, urgency: float = 0.0) -> np.ndarray:
    """Speech-like noise: a buzzing glottal source and breath through moving vowel formants,
    chopped into syllables. `urgency` (0–1) raises the pitch, the pace and the shouting."""
    pitch *= 1 + 0.5 * urgency
    rate *= 1 + 0.4 * urgency
    out = []
    for i in range(syllables):
        length = (0.6 + rng.random() * 0.8) / rate
        n = samples(length)
        contour = pitch * (1 + 0.12 * np.sin(np.linspace(0, np.pi, n)) * (1 if i % 2 else -1) + rng.normal(0, 0.01))
        glottal = tone(contour, length, "saw")
        breath = white(rng, length) * 0.25
        src = glottal + breath
        f1, f2, f3 = _FORMANTS[int(rng.integers(len(_FORMANTS)))]
        voiced = resonator(src, f1, 6) + 0.7 * resonator(src, f2, 8) + 0.35 * resonator(src, f3, 10)
        env = adsr(length, 0.02, length * 0.3, 0.7, length * 0.3)
        out.append(voiced * env)
        if rng.random() < 0.25 + 0.2 * (1 - urgency):
            out.append(np.zeros(samples(0.04 + rng.random() * 0.08)))
    y = np.concatenate(out)
    return drive(normalize(y, 0), 1.5 + 3 * urgency)


def radio_call(rng: np.random.Generator, syllables: int, pitch: float = 120, urgency: float = 0.0, hiss: float = 0.04) -> np.ndarray:
    """Squelch, a garbled line, squelch."""
    voice = radio_band(garble(rng, syllables, pitch=pitch, urgency=urgency), rng, hiss=hiss)
    return np.concatenate([squelch(rng, 0.08, 0.4), normalize(voice, -2), squelch(rng, 0.12, 0.45)])


# --- weapons and blasts -------------------------------------------------------------------------


def gunshot(rng: np.random.Generator, crack: float = 1.0, body_hz: float = 1800, body_tau: float = 0.05, thump_hz: float = 90, thump: float = 0.6, tail: float = 0.5, wet: float = 0.4) -> np.ndarray:
    """A single report: a supersonic crack, the muzzle blast's body, a low thump and the
    outdoor tail."""
    length = 0.25
    c = highpass(white(rng, 0.006), 2500) * decay(0.006, 0.0015, attack=0.0002)
    body = lowpass(white(rng, length), body_hz) * decay(length, body_tau, attack=0.0005)
    th = tone(sweep(thump_hz * 1.6, thump_hz, length), length) * decay(length, body_tau * 1.2, attack=0.0005)
    shot = mix((c, crack), (normalize(body, 0), 1.0), (th, thump))
    return outdoors(shot, rng, tail=tail, wet=wet)


def burst(rng: np.random.Generator, rounds: int, rps: float, shot_fn, jitter: float = 0.08) -> np.ndarray:
    layers, at = [], []
    t = 0.0
    for i in range(rounds):
        layers.append((shot_fn(rng), 1.0 - 0.15 * rng.random()))
        at.append(t)
        t += (1 / rps) * (1 + rng.uniform(-jitter, jitter))
    return mix(*layers, at=at)


def explosion(rng: np.random.Generator, seconds: float = 2.5, size: float = 1.0, crack: float = 0.6, debris: float = 0.3) -> np.ndarray:
    """A blast: a sharp front, a falling-cutoff rumble, a sub drop and falling debris.
    `size` > 1 is bigger: lower, longer."""
    seconds *= size**0.5
    n = samples(seconds)
    front = highpass(white(rng, 0.02), 1200) * decay(0.02, 0.004, attack=0.0003)
    rumble_src = 0.6 * brown(rng, seconds) + 0.4 * white(rng, seconds)
    cutoff = 150 + 4500 / size * np.exp(-t_axis(n) / (0.12 * size))
    rumble = moving_lowpass(rumble_src, cutoff) * decay(seconds, 0.35 * size, attack=0.002)
    sub = tone(sweep(75 / size**0.3, 32, seconds), seconds) * decay(seconds, 0.3 * size, attack=0.002)
    out = mix((front, crack), (normalize(rumble, 0), 1.0), (sub, 0.8))
    if debris > 0:
        bits = np.zeros(n)
        for _ in range(int(40 * size)):
            s = int(n * (0.08 + 0.6 * rng.random() ** 1.5))
            hit = highpass(white(rng, 0.01), 2000) * decay(0.01, 0.002) * rng.random()
            bits[s : s + len(hit)] += hit[: n - s]
        out = mix((out, 1.0), (lowpass(bits, 6000), debris))
    return outdoors(out, rng, tail=0.9 * size, wet=0.3, dark=1500)


def second_half(x: np.ndarray) -> np.ndarray:
    """The second of two periods: for loops whose filters must settle before the seam."""
    return x[len(x) // 2 :]
