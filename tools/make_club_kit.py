#!/usr/bin/env python3
"""Makes the built-in club kit (`kit:club`): one-shots for house, techno, EDM and drum & bass.

Everything is synthesised here with numpy and scipy, so the kit has no licence questions. Run it from the repo:

    python3 tools/make_club_kit.py            # writes assets/kits/club/*.wav and kit.json
    python3 tools/make_club_kit.py --report   # also prints length, peak, loudness and brightness per sound

Files are 24-bit, 48 kHz, peaking at -1 dBFS. The sound design notes sit beside each function.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np
from scipy import signal

SR = 48000
PEAK = 10 ** (-1 / 20)  # -1 dBFS
OUT = Path(__file__).resolve().parent.parent / "assets" / "kits" / "club"


# ------------------------------------------------------------------ helpers

def n_of(s):
    return int(round(s * SR))


def secs(n):
    return np.arange(n) / SR


def rng(seed):
    return np.random.default_rng(seed)


def noise(n, seed):
    return rng(seed).standard_normal(n)


def stereo(x):
    return x if x.ndim == 2 else np.stack([x, x], 1)


def pan(x, p):
    a = (p + 1) * np.pi / 4
    return np.stack([x * np.cos(a), x * np.sin(a)], 1) * np.sqrt(2)


def _sos(kind, f, order=2):
    f = np.clip(np.asarray(f, float), 10, SR * 0.49)
    return signal.butter(order, f, btype=kind, fs=SR, output="sos")


def lp(x, f, order=2):
    return signal.sosfilt(_sos("lowpass", f, order), x, axis=0)


def hp(x, f, order=2):
    return signal.sosfilt(_sos("highpass", f, order), x, axis=0)


def bp(x, f1, f2, order=2):
    return signal.sosfilt(_sos("bandpass", [f1, f2], order), x, axis=0)


def peak_eq(x, f, gain_db, q=1.0):
    """RBJ peaking filter."""
    a = 10 ** (gain_db / 40)
    w = 2 * np.pi * f / SR
    al = np.sin(w) / (2 * q)
    b = [1 + al * a, -2 * np.cos(w), 1 - al * a]
    d = [1 + al / a, -2 * np.cos(w), 1 - al / a]
    return signal.lfilter(np.array(b) / d[0], np.array(d) / d[0], x, axis=0)


def svf(x, cutoff, res=0.7, mode="lp"):
    """Zero-delay state-variable filter with a per-sample cutoff. res is Q."""
    x = np.asarray(x, float)
    cutoff = np.broadcast_to(np.clip(cutoff, 15, SR * 0.45), x.shape[:1])
    g = np.tan(np.pi * cutoff / SR)
    k = 1.0 / res
    a1 = 1 / (1 + g * (g + k))
    chans = [x] if x.ndim == 1 else [x[:, c] for c in range(x.shape[1])]
    outs = []
    for ch in chans:
        y = np.zeros_like(ch)
        ic1 = ic2 = 0.0
        for i in range(len(ch)):
            gi = g[i]
            a = a1[i]
            v3 = ch[i] - ic2
            v1 = a * ic1 + gi * a * v3
            v2 = ic2 + gi * v1
            ic1 = 2 * v1 - ic1
            ic2 = 2 * v2 - ic2
            if mode == "lp":
                y[i] = v2
            elif mode == "bp":
                y[i] = v1
            else:
                y[i] = ch[i] - k * v1 - v2
        outs.append(y)
    return outs[0] if x.ndim == 1 else np.stack(outs, 1)


def phase(freq, n):
    return np.cumsum(np.broadcast_to(freq, (n,))) / SR


def saw(freq, n, ph0=0.0):
    """Band-limited saw (polyBLEP)."""
    f = np.broadcast_to(np.asarray(freq, float), (n,))
    dt = f / SR
    p = (ph0 + np.cumsum(dt)) % 1.0
    y = 2 * p - 1
    m = p < dt
    t = p[m] / dt[m]
    y[m] -= t + t - t * t - 1
    m = p > 1 - dt
    t = (p[m] - 1) / dt[m]
    y[m] -= t * t + t + t + 1
    return y


def square(freq, n, ph0=0.0, pw=0.5):
    return 0.5 * (saw(freq, n, ph0) - saw(freq, n, ph0 + pw))


def drive(x, amt):
    return np.tanh(x * amt) / np.tanh(amt)


def env(t, attack, decay):
    return np.clip(t / max(attack, 1e-6), 0, 1) * np.exp(-t / decay)


def fade(x, fin=0.0, fout=0.0):
    x = x.copy()
    n = len(x)
    if fin > 0:
        k = min(n, n_of(fin))
        r = np.linspace(0, 1, k)
        x[:k] *= r if x.ndim == 1 else r[:, None]
    if fout > 0:
        k = min(n, n_of(fout))
        r = np.linspace(1, 0, k) ** 2
        x[n - k:] *= r if x.ndim == 1 else r[:, None]
    return x


def norm(x, peak=PEAK):
    m = np.max(np.abs(x))
    return x * (peak / m) if m > 0 else x


def width(x, w):
    x = stereo(x)
    m = (x[:, 0] + x[:, 1]) / 2
    s = (x[:, 0] - x[:, 1]) / 2 * w
    return np.stack([m + s, m - s], 1)


def make_ir(rt60, n_s, pre=0.012, bright=7000, seed=7, dark_end=2500):
    """A stereo plate/hall impulse: decaying noise that darkens as it fades, with early taps."""
    n = n_of(n_s)
    t = secs(n)
    r = rng(seed)
    ir = np.zeros((n, 2))
    for c in range(2):
        nz = r.standard_normal(n) * np.exp(-6.9 * t / rt60)
        # darken over time: crossfade a bright and a dark copy
        k = np.clip(t / (rt60 * 0.6), 0, 1)
        nz = lp(nz, bright) * (1 - k) + lp(nz, dark_end) * k
        ir[:, c] = nz
    d = n_of(pre)
    ir = np.concatenate([np.zeros((d, 2)), ir])[:n]
    for k in range(6):
        at = d + n_of(0.003 + 0.007 * k * (1 + 0.3 * r.random()))
        if at < n:
            ir[at, k % 2] += 0.6 * 0.8 ** k
    ir = hp(ir, 200)
    return ir / np.sqrt(np.sum(ir ** 2) / 2)


def reverb(x, rt60, n_s=None, seed=7, bright=7000, pre=0.012):
    x = stereo(x)
    ir = make_ir(rt60, n_s or rt60 * 1.2, pre=pre, bright=bright, seed=seed)
    out = np.stack([signal.fftconvolve(x[:, c], ir[:, c]) for c in range(2)], 1)
    return out


def pad_to(x, n):
    x = stereo(x) if x.ndim == 2 else x
    if len(x) >= n:
        return x[:n]
    z = np.zeros((n - len(x),) + x.shape[1:])
    return np.concatenate([x, z])


# ------------------------------------------------------------------ drums
# Tuned to F (about 43.7 Hz fundamental) for kicks: sits under most club keys.
KICK_F = 43.65


def kick():
    """Modern house/EDM kick: fast pitch drop from 280 Hz, a short click and a mid knock, short tail, gently saturated."""
    n = n_of(0.42)
    t = secs(n)
    f = KICK_F + 240 * np.exp(-t / 0.012) + 55 * np.exp(-t / 0.055)
    body = np.sin(2 * np.pi * phase(f, n))
    amp = np.where(t < 0.06, 1.0, np.exp(-(t - 0.06) / 0.10))
    body *= amp
    click = hp(noise(n, 1), 3000) * np.exp(-t / 0.0015) * 0.7
    knock = np.sin(2 * np.pi * phase(180 * np.exp(-t / 0.05) + 120, n)) * np.exp(-t / 0.012) * 0.35
    x = drive(body + click + knock, 2.0)
    x = lp(x, 14000)
    return norm(fade(x, 0.0003, 0.05))


def kick_hard():
    """Big-room / hard kick: a very fast drop, a long flat body driven hard into a distorted tone, a hard click."""
    n = n_of(0.5)
    t = secs(n)
    f = KICK_F * 1.1 + 600 * np.exp(-t / 0.008) + 90 * np.exp(-t / 0.04)
    body = np.sin(2 * np.pi * phase(f, n))
    amp = np.where(t < 0.18, 1.0, np.exp(-(t - 0.18) / 0.06))
    x = drive(body * amp, 7.0)
    x = bp(x, 35, 6000)
    x = peak_eq(x, 120, 3, 0.8)
    x += hp(noise(n, 2), 2500) * np.exp(-t / 0.0025) * 0.9
    x += np.sin(2 * np.pi * 1700 * t) * np.exp(-t / 0.004) * 0.3
    x = drive(x, 1.6)
    return norm(fade(x, 0.0003, 0.04))


def kick_sub():
    """Long 808: a round sine that glides down a little and rings about 1.6 s, light saturation for harmonics."""
    n = n_of(1.9)
    t = secs(n)
    f = KICK_F + 120 * np.exp(-t / 0.02) + 4 * np.exp(-t / 0.4)
    body = np.sin(2 * np.pi * phase(f, n))
    amp = np.where(t < 0.02, 1.0, np.exp(-(t - 0.02) / 0.55))
    x = body * amp
    x = drive(x * 1.0, 1.8) * 0.85 + x * 0.15
    click = hp(noise(n, 3), 2000) * np.exp(-t / 0.002) * 0.25
    x = lp(x + click, 9000)
    return norm(fade(x, 0.0003, 0.12))


def _clap_core(seed, tail=0.18, room=0.22, bright=1.0):
    n = n_of(0.6)
    t = secs(n)
    out = np.zeros((n, 2))
    r = rng(seed)
    common = r.standard_normal(n)
    for c in range(2):
        nz = 0.65 * common + 0.35 * r.standard_normal(n)
        e = np.zeros(n)
        for k, (d, g) in enumerate(((0.0, 0.7), (0.008, 0.85), (0.017, 0.95), (0.027, 1.0))):
            d += 0.0007 * c * k
            tt = t - d
            e = np.maximum(e, np.where(tt >= 0, np.exp(-np.maximum(tt, 0) / (0.004 if k < 3 else 0.010)), 0) * g)
        tt = t - 0.027
        e += np.where(tt >= 0, np.exp(-np.maximum(tt, 0) / tail), 0) * 0.3
        body = bp(nz, 900, 2800) + bp(nz, 5000, 11000) * 0.18 * bright
        out[:, c] = body * e
    out = out + reverb(out, 0.8, seed=seed + 3)[:n] * room
    out = peak_eq(out, 1200, 3, 1.0)
    return fade(out, 0, 0.08)


def clap():
    """Layered clap: four bursts spread a little in stereo, a band-passed body with air on top, a short room."""
    return norm(_clap_core(11))


def snare():
    """Big EDM snare: a pitched body at 190 Hz, a bright noise burst, a clap layered on top, a plate tail."""
    n = n_of(0.6)
    t = secs(n)
    f = 190 + 150 * np.exp(-t / 0.01)
    body = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.07)
    body += np.sin(2 * np.pi * phase(f * 1.62, n)) * np.exp(-t / 0.04) * 0.4
    nz = bp(noise(n, 21), 1500, 9000) * np.exp(-t / 0.13) * (1 - np.exp(-t / 0.0006))
    nz += bp(noise(n, 22), 3500, 8000) * np.exp(-t / 0.05) * 0.4
    x = stereo(drive(body * 0.9 + nz * 1.2, 2.2)) * 0.8
    x += _clap_core(23, tail=0.2, room=0.1)[:n] * 0.6
    x = x + reverb(x, 1.2, seed=24)[:n] * 0.2
    return norm(fade(x, 0, 0.1))


def snare_tight():
    """Short dry snare for rolls and drum & bass: snappy body, short noise, no room."""
    n = n_of(0.22)
    t = secs(n)
    f = 220 + 180 * np.exp(-t / 0.008)
    body = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.04)
    nz = bp(noise(n, 31), 2000, 10000) * np.exp(-t / 0.05) * (1 - np.exp(-t / 0.0004))
    x = drive(body * 0.8 + nz * 1.1, 2.5)
    x = peak_eq(x, 4000, 3, 0.9)
    return norm(fade(x, 0, 0.03))


def rim():
    """Rimshot click: two short resonances at about 500 Hz and 1.7 kHz with a tick."""
    n = n_of(0.12)
    t = secs(n)
    x = np.sin(2 * np.pi * 510 * t) * np.exp(-t / 0.012) + np.sin(2 * np.pi * 1730 * t) * np.exp(-t / 0.008) * 0.6
    x += hp(noise(n, 41), 4000) * np.exp(-t / 0.001) * 0.6
    x = drive(x, 1.8)
    return norm(fade(x, 0, 0.02))


_METAL = np.array([205.3, 304.4, 369.6, 522.7, 540.0, 800.0]) * 1.6


def _metal(n, seed):
    r = rng(seed)
    x = np.zeros(n)
    for k, f in enumerate(_METAL):
        x += square(f * (1 + 0.004 * k), n, r.random())
    return x


def _hat(decay, length, seed, tone=1.0):
    n = n_of(length)
    t = secs(n)
    m = bp(_metal(n, seed), 7500 * tone, 16000)
    nz = bp(noise(n, seed + 100), 7000 * tone, 15000, 3)
    e = np.exp(-t / decay) * (1 - np.exp(-t / 0.0003))
    x = (m * 0.45 + nz) * e
    x = peak_eq(x, 11000, 3, 0.8)
    return fade(x, 0, min(0.02, length / 3))


def hat():
    """Closed hat: metallic square cluster plus high noise, 25 ms decay, a touch of stereo."""
    x = _hat(0.025, 0.09, 51)
    y = _hat(0.025, 0.09, 52)
    return norm(np.stack([x * 0.75 + y * 0.25, x * 0.6 + y * 0.4], 1))


def open_hat():
    """Open hat: same metal, 180 ms decay, wide. Choked by the closed hat."""
    x = _hat(0.18, 0.55, 61, 0.95)
    y = _hat(0.18, 0.55, 62, 0.95)
    return norm(np.stack([x * 0.7 + y * 0.3, x * 0.3 + y * 0.7], 1))


def ride():
    """Ride: bright ping at about 3.4 kHz over a long metallic wash."""
    n = n_of(2.2)
    t = secs(n)
    out = np.zeros((n, 2))
    for c in range(2):
        m = bp(_metal(n, 71 + c) + _metal(n, 81 + c) * 0.6, 4000, 14000)
        wash = m * np.exp(-t / 0.9) * 0.4
        ping = (np.sin(2 * np.pi * 3420 * t) + 0.5 * np.sin(2 * np.pi * 5130 * t)) * np.exp(-t / 0.35) * 0.35
        tick = hp(noise(n, 91 + c), 6000) * np.exp(-t / 0.004) * 0.5
        out[:, c] = wash + ping + tick
    return norm(fade(out, 0, 0.3))


def crash():
    """Crash: two dense metal layers and bright noise, 2.5 s, wide."""
    n = n_of(3.0)
    t = secs(n)
    out = np.zeros((n, 2))
    for c in range(2):
        m = bp(_metal(n, 101 + 10 * c) + _metal(n, 121 + c) * 0.7, 3000, 16000)
        nz = hp(noise(n, 131 + c), 4500)
        e = np.exp(-t / 0.95) * (1 - np.exp(-t / 0.001))
        out[:, c] = (m * 0.35 + nz * 0.8) * e
    out = width(out, 0.6)
    out = lp(out, 15000)
    out = peak_eq(out, 9000, 2, 0.7)
    return norm(fade(out, 0, 0.4))


def impact():
    """Drop impact: a sub boom falling from 130 to 32 Hz, a noise slam and a long dark hall."""
    n = n_of(4.0)
    t = secs(n)
    f = 32 + 100 * np.exp(-t / 0.15)
    boom = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 1.0) * (1 - np.exp(-t / 0.002))
    boom = drive(boom * 1.3, 1.8)
    slam = lp(noise(n, 141), 3000) * np.exp(-t / 0.1)
    tail = reverb(slam, 3.5, n_s=3.8, seed=142, bright=4500)[:n]
    x = stereo(boom) + stereo(slam) * 0.45 + tail * 0.8
    return norm(fade(x, 0, 0.6))


def tom(f0, seed):
    n = n_of(0.7)
    t = secs(n)
    f = f0 * (1 + 0.5 * np.exp(-t / 0.03))
    x = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.25)
    x += np.sin(2 * np.pi * phase(f * 1.5, n)) * np.exp(-t / 0.1) * 0.25
    x += hp(noise(n, seed), 1500) * np.exp(-t / 0.008) * 0.4
    x = drive(x, 1.6)
    x = stereo(x) + reverb(x, 0.9, seed=seed)[:n] * 0.12
    return norm(fade(x, 0, 0.1))


def tom_lo():
    """Electronic low tom, about 98 Hz, with a short pitch drop."""
    return tom(98, 151)


def tom_hi():
    """Electronic high tom, about 165 Hz."""
    return tom(165, 161)


def snap():
    """Finger snap: a tight bright burst around 2.5 kHz and a tiny room."""
    n = n_of(0.25)
    t = secs(n)
    x = bp(noise(n, 171), 1800, 5500) * np.exp(-t / 0.012) * (1 - np.exp(-t / 0.0004))
    x += np.sin(2 * np.pi * 2300 * t) * np.exp(-t / 0.006) * 0.4
    x = stereo(x) + reverb(x, 0.4, seed=172)[:n] * 0.12
    return norm(fade(x, 0, 0.04))


def shaker():
    """Shaker: two quick grains of high band-passed noise."""
    n = n_of(0.14)
    t = secs(n)
    e = (1 - np.exp(-t / 0.008)) * np.exp(-t / 0.03)
    e += np.where(t > 0.035, (1 - np.exp(-(t - 0.035) / 0.004)) * np.exp(-(t - 0.035) / 0.02), 0) * 0.5
    x = bp(noise(n, 181), 5000, 13000) * e
    return norm(fade(stereo(x) * [0.9, 1.0], 0, 0.02))


# ------------------------------------------------------------------ FX

def riser(dur, seed):
    """Riser of a fixed length: filtered white noise sweeping 300 Hz to 14 kHz with rising resonance, and a supersaw
    climbing two octaves underneath, both swelling to the end, widening as they go."""
    n = n_of(dur)
    t = secs(n)
    k = t / dur
    cut = 300 * (14000 / 300) ** (k ** 1.4)
    out = np.zeros((n, 2))
    amp = 0.05 + 0.95 * k ** 2.0
    for c in range(2):
        nz = noise(n, seed + c)
        y = svf(nz, cut, 1.5 + 3 * k, "bp") * 0.8 + svf(nz, cut * 0.6, 0.7, "hp") * 0.3
        out[:, c] = y * amp
    # pitched layer: 7 detuned saws rising 24 semitones (F3 -> F5)
    f = 174.6 * 2 ** (24 * k ** 1.6 / 12)
    syn = np.zeros((n, 2))
    r = rng(seed + 9)
    for j, d in enumerate(np.linspace(-1, 1, 7)):
        v = saw(f * 2 ** (d * 0.2 / 12), n, r.random())
        syn += pan(v, d * 0.9) * 0.25
    syn = hp(syn, 200)
    syn = svf(syn, 800 * (16000 / 800) ** k, 1.0, "lp")
    out = out + syn * (amp * 0.6)[:, None]
    out = width(out, 0.8)
    return norm(fade(out, 0.01, 0.005))


def riser_2s():
    return riser(2.0, 201)


def riser_4s():
    return riser(4.0, 211)


def riser_8s():
    return riser(8.0, 221)


def downlifter():
    """Downlifter: noise falling from 12 kHz to 150 Hz through a resonant low-pass, with a falling sine, 3 s."""
    dur = 3.0
    n = n_of(dur)
    t = secs(n)
    cut = 12000 * (150 / 12000) ** ((t / dur) ** 0.6)
    out = np.zeros((n, 2))
    amp = np.exp(-t / 1.1)
    for c in range(2):
        out[:, c] = svf(noise(n, 231 + c), cut, 2.0, "lp") * amp
    tone = np.sin(2 * np.pi * phase(400 * np.exp(-t / 0.6) + 40, n)) * np.exp(-t / 0.8) * 0.4
    out += stereo(tone)
    out = out + reverb(out, 2.0, seed=232)[:n] * 0.3
    return norm(fade(out, 0.003, 0.3))


def noise_sweep():
    """Up-down noise sweep (a 'whoosh'), 2 s: band-pass noise rising then falling, panning left to right."""
    dur = 2.0
    n = n_of(dur)
    t = secs(n)
    k = np.sin(np.pi * t / dur)
    cut = 400 * (10000 / 400) ** k
    x = svf(noise(n, 241), cut, 3.0, "bp") * k ** 1.5
    p = np.linspace(-0.8, 0.8, n)
    a = (p + 1) * np.pi / 4
    out = np.stack([x * np.cos(a), x * np.sin(a)], 1) * np.sqrt(2)
    out = out + reverb(x, 1.4, seed=242)[:n] * 0.25
    return norm(fade(out, 0.01, 0.05))


def siren():
    """Dub siren, 2.5 s: square and saw sliding up and down a fifth at 0.8 Hz, nasal band-pass, echo and room."""
    dur = 2.5
    n = n_of(dur)
    t = secs(n)
    lfo = 0.5 - 0.5 * np.cos(2 * np.pi * 0.8 * t)
    f = 740 * 2 ** ((lfo * 7 - 3.5) / 12)
    x = square(f, n) * 0.6 + saw(f * 1.004, n) * 0.5
    x = bp(x, 500, 5000)
    x = drive(x, 2.5)
    x = peak_eq(x, 1800, 5, 1.2)
    wet = np.zeros(n)
    d = n_of(0.266)
    for k in range(1, 6):
        if k * d < n:
            wet[k * d:] += x[: n - k * d] * 0.45 ** k
    out = stereo(x) + np.stack([wet, np.roll(wet, n_of(0.013))], 1) * 0.5 + reverb(x, 1.4, seed=251)[:n] * 0.25
    return norm(fade(out, 0.02, 0.2))


def air_horn():
    """DJ air horn, one 0.6 s blast: four raspy saws in a fifth and an octave, a 93 Hz rasp, sagging at the end."""
    length = 0.6
    n = n_of(length + 0.5)
    t = secs(n)
    sag = -2.0 * (np.maximum(t - (length - 0.08), 0) / 0.2) ** 1.5
    flutter = 1 + 0.004 * np.sin(2 * np.pi * 31 * t)
    x = np.zeros(n)
    r = rng(261)
    for mul, g in ((1.0, 1.0), (1.5, 0.75), (2.0, 0.4), (1.006, 0.6)):
        x += saw(370 * mul * 2 ** (sag / 12) * flutter, n, r.random()) * g
    x *= 1 + 0.25 * np.sin(2 * np.pi * 93 * t)
    x = drive(x * 0.8, 3.0)
    x = bp(x, 380, 5000)
    x = peak_eq(x, 1100, 7, 1.4)
    x = peak_eq(x, 2600, 4, 2.0)
    e = np.clip(t / 0.008, 0, 1) * np.where(t < length, 1.0, np.exp(-(t - length) / 0.03))
    x *= e
    out = stereo(x) + reverb(x, 1.3, seed=262)[:n] * 0.3
    return norm(fade(out, 0, 0.1))


def reverse_cymbal():
    """Reversed crash, 2 s, swelling into the next downbeat (ends at full level)."""
    c = crash()
    n = n_of(2.0)
    y = c[:n][::-1].copy()
    return norm(fade(y, 0.05, 0.004))


# ------------------------------------------------------------------ the kit

ROWS = [
    ("kick", kick, {}),
    ("kick-hard", kick_hard, {}),
    ("kick-sub", kick_sub, {}),
    ("clap", clap, {}),
    ("snare", snare, {}),
    ("snare-tight", snare_tight, {}),
    ("rim", rim, {}),
    ("hat", hat, {"choke": "hat"}),
    ("open-hat", open_hat, {"choke": "hat"}),
    ("ride", ride, {}),
    ("crash", crash, {}),
    ("impact", impact, {}),
    ("riser-2s", riser_2s, {"vel_amount": 0.5}),
    ("riser-4s", riser_4s, {"vel_amount": 0.5}),
    ("riser-8s", riser_8s, {"vel_amount": 0.5}),
    ("downlifter", downlifter, {"vel_amount": 0.5}),
    ("noise-sweep", noise_sweep, {"vel_amount": 0.5}),
    ("siren", siren, {"vel_amount": 0.5}),
    ("air-horn", air_horn, {"vel_amount": 0.5}),
    ("reverse-cymbal", reverse_cymbal, {"vel_amount": 0.5}),
    ("snap", snap, {}),
    ("shaker", shaker, {}),
    ("tom-lo", tom_lo, {}),
    ("tom-hi", tom_hi, {}),
]

# Rough levels so a kit played at full velocity sits together before any mixing.
GAIN = {"hat": -6, "open-hat": -7, "shaker": -9, "ride": -8, "crash": -6, "rim": -4, "snap": -4,
        "riser-2s": -4, "riser-4s": -4, "riser-8s": -4, "downlifter": -4, "noise-sweep": -5,
        "siren": -6, "air-horn": -5, "reverse-cymbal": -5, "impact": -2, "tom-lo": -3, "tom-hi": -3}


def write_wav24(path, x):
    x = np.clip(x, -1, 1)
    ch = 1 if x.ndim == 1 else x.shape[1]
    q = np.round(x * 8388607).astype(np.int32).reshape(-1)
    b = q.astype("<i4").view(np.uint8).reshape(-1, 4)[:, :3].tobytes()
    hdr = b"RIFF" + struct.pack("<I", 36 + len(b)) + b"WAVE"
    hdr += b"fmt " + struct.pack("<IHHIIHH", 16, 1, ch, SR, SR * ch * 3, ch * 3, 24)
    hdr += b"data" + struct.pack("<I", len(b))
    path.write_bytes(hdr + b)


def describe(x):
    m = x if x.ndim == 1 else x.mean(1)
    peak = 20 * np.log10(np.max(np.abs(x)) + 1e-12)
    e = np.abs(signal.hilbert(m))
    e = lp(e, 50)
    top = np.max(e)
    above = np.where(e > top * 10 ** (-40 / 20))[0]
    decay = above[-1] / SR if len(above) else 0
    spec = np.abs(np.fft.rfft(m * np.hanning(len(m))))
    fr = np.fft.rfftfreq(len(m), 1 / SR)
    cen = np.sum(fr * spec) / np.sum(spec)
    low = 20 * np.log10(np.sum(spec[(fr < 120)] ** 2) / np.sum(spec ** 2) + 1e-12) * 0.5 * 2
    stereo_w = 0.0
    if x.ndim == 2:
        s = (x[:, 0] - x[:, 1]) / 2
        mm = (x[:, 0] + x[:, 1]) / 2
        stereo_w = np.sqrt(np.mean(s ** 2) / (np.mean(mm ** 2) + 1e-12))
    return f"{len(m) / SR:5.2f} s  peak {peak:+5.1f} dBFS  -40 dB at {decay:5.2f} s  centre {cen:6.0f} Hz  below 120 Hz {low:+5.1f} dB  side/mid {stereo_w:4.2f}"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    rows = {}
    report = "--report" in sys.argv
    for name, fn, extra in ROWS:
        x = fn()
        x = norm(x)
        write_wav24(OUT / f"{name}.wav", x.astype(np.float64))
        row = {"file": f"{name}.wav"}
        if name in GAIN:
            row["gain_db"] = GAIN[name]
        row.update(extra)
        rows[name] = row
        if report:
            print(f"{name:15} {describe(x)}")
    kit = {"id": "club", "name": "Club", "description": "Electronic one-shots for house, techno, EDM and drum & bass: kicks, claps, snares, hats, cymbals, toms, risers and effects. Made in tools/make_club_kit.py.", "rows": rows}
    (OUT / "kit.json").write_text(json.dumps(kit, indent=1) + "\n")
    print(f"wrote {len(rows)} sounds to {OUT}")


if __name__ == "__main__":
    main()
