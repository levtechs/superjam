#!/usr/bin/env python3
"""Makes the built-in house kit (`kit:house`): drum-machine one-shots in the spirit of the classic house and
techno boxes (a round punchy kick, a clap, a snare, metallic hats and ride, rim, shaker, toms, crash).

Everything is synthesised here with numpy and scipy (helpers shared with make_club_kit.py), so the kit is the
project's own work (CC0) and has no licence questions. Run it from the repo:

    python3 tools/make_house_kit.py            # writes assets/kits/house/*.wav and kit.json
    python3 tools/make_house_kit.py --report   # also prints length, peak, decay and brightness per sound

Files are 24-bit, 48 kHz, peaking at -1 dBFS.
"""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from make_club_kit import (  # noqa: E402
    SR, bp, describe, drive, fade, hp, lp, n_of, noise, norm, peak_eq, phase, reverb, rng, secs, square, stereo,
    width, write_wav24,
)

OUT = Path(__file__).resolve().parent.parent / "assets" / "kits" / "house"

# The drum machine's six detuned square oscillators for its cymbals (ratios of the classic metal cluster).
_METAL = np.array([263.0, 400.0, 421.0, 474.0, 587.0, 845.0]) * 1.9


def metal(n, seed, spread=1.0):
    r = rng(seed)
    x = np.zeros(n)
    for k, f in enumerate(_METAL):
        x += square(f * (1 + 0.003 * k * spread), n, r.random())
    return x


def kick():
    """Round house kick: a sine falling from about 190 Hz to 50 Hz, a short beater click, about 0.45 s, a little drive."""
    n = n_of(0.55)
    t = secs(n)
    f = 50 + 140 * np.exp(-t / 0.022) + 30 * np.exp(-t / 0.09)
    body = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.15) * (1 - np.exp(-t / 0.0005))
    click = lp(hp(noise(n, 201), 1500), 9000) * np.exp(-t / 0.002) * 0.45
    tick = np.sin(2 * np.pi * 1100 * t) * np.exp(-t / 0.003) * 0.25
    x = drive(body + click + tick, 1.7)
    return norm(fade(x, 0.0002, 0.08))


def kick_long():
    """Longer, deeper kick for deep house and techno: the same shape with a 0.9 s tail, tuned lower."""
    n = n_of(1.0)
    t = secs(n)
    f = 45 + 120 * np.exp(-t / 0.025) + 20 * np.exp(-t / 0.15)
    body = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.38) * (1 - np.exp(-t / 0.0006))
    click = lp(hp(noise(n, 211), 1500), 7000) * np.exp(-t / 0.0018) * 0.35
    x = drive(body + click, 2.2)
    return norm(fade(x, 0.0002, 0.15))


def clap():
    """Drum-machine clap: three quick bursts and a longer one of band-passed noise, a small room, slightly wide."""
    n = n_of(0.7)
    t = secs(n)
    out = np.zeros((n, 2))
    r = rng(221)
    common = r.standard_normal(n)
    for c in range(2):
        nz = 0.75 * common + 0.25 * r.standard_normal(n)
        e = np.zeros(n)
        for k, d in enumerate((0.0, 0.010, 0.021)):
            tt = t - d - 0.0005 * c * k
            e = np.maximum(e, np.where(tt >= 0, np.exp(-np.maximum(tt, 0) / 0.0035), 0))
        tt = t - 0.031
        e += np.where(tt >= 0, np.exp(-np.maximum(tt, 0) / 0.11), 0) * 0.85
        out[:, c] = bp(nz, 800, 3200) * e + bp(nz, 4000, 9000) * e * 0.12
    out = out + reverb(out, 0.6, seed=222, bright=6000)[:n] * 0.18
    out = peak_eq(out, 1100, 2.5, 1.0)
    return norm(fade(out, 0, 0.1))


def snare():
    """Drum-machine snare: two tuned tones at about 180 and 330 Hz with a snappy noise, short and dry."""
    n = n_of(0.35)
    t = secs(n)
    tone = np.sin(2 * np.pi * phase(180 + 60 * np.exp(-t / 0.01), n)) * np.exp(-t / 0.06)
    tone += np.sin(2 * np.pi * phase(330 + 80 * np.exp(-t / 0.01), n)) * np.exp(-t / 0.035) * 0.6
    snap = hp(lp(noise(n, 231), 7000, 4), 1000) * np.exp(-t / 0.08) * (1 - np.exp(-t / 0.0004))
    x = drive(tone * 1.0 + snap * 0.7, 1.6)
    x = peak_eq(x, 3500, 2, 0.8)
    x = stereo(x) + reverb(x, 0.5, seed=232)[:n] * 0.08
    return norm(fade(x, 0, 0.05))


def rim():
    """Rim shot: a hard, hollow click at about 1.7 kHz and 450 Hz, very short."""
    n = n_of(0.1)
    t = secs(n)
    x = np.sin(2 * np.pi * 1690 * t) * np.exp(-t / 0.006) + np.sin(2 * np.pi * 455 * t) * np.exp(-t / 0.01) * 0.7
    x += hp(noise(n, 241), 3000) * np.exp(-t / 0.0008) * 0.5
    x = bp(drive(x, 2.0), 300, 9000)
    return norm(fade(x, 0, 0.02))


def _hat(decay, length, seed):
    n = n_of(length)
    t = secs(n)
    m = hp(bp(metal(n, seed), 6000, 15000), 7000, 4)
    nz = hp(noise(n, seed + 50), 9000, 2) * 0.25
    e = np.exp(-t / decay) * (1 - np.exp(-t / 0.0004))
    x = lp((m + nz) * e, 14000)
    return fade(x, 0, min(0.02, length / 3))


def hat():
    """Closed hat: the metal cluster high-passed hard, about 40 ms, centred."""
    x = _hat(0.03, 0.12, 251)
    y = _hat(0.03, 0.12, 252)
    return norm(np.stack([x * 0.8 + y * 0.2, x * 0.7 + y * 0.3], 1))


def open_hat():
    """Open hat: the same metal ringing about 0.3 s. Choked by the closed hat."""
    x = _hat(0.2, 0.7, 261)
    y = _hat(0.2, 0.7, 262)
    return norm(np.stack([x * 0.75 + y * 0.25, x * 0.4 + y * 0.6], 1))


def ride():
    """Ride: the metal cluster an octave down with a ping, a long shimmering 1.6 s wash."""
    n = n_of(2.0)
    t = secs(n)
    out = np.zeros((n, 2))
    for c in range(2):
        m = bp(metal(n, 271 + c, 2.0) * 0.6 + metal(n, 281 + c) * 0.4, 3500, 13000)
        wash = m * np.exp(-t / 0.55) * (1 - np.exp(-t / 0.0005))
        ping = np.sin(2 * np.pi * 2960 * t) * np.exp(-t / 0.25) * 0.3
        out[:, c] = wash + ping
    out = width(out, 0.5)
    return norm(fade(out, 0, 0.3))


def crash():
    """Crash: dense metal and bright noise, 2 s, wide."""
    n = n_of(2.6)
    t = secs(n)
    out = np.zeros((n, 2))
    for c in range(2):
        m = bp(metal(n, 291 + 10 * c, 3.0) + metal(n, 301 + c, 1.5) * 0.7, 2500, 15000)
        nz = hp(noise(n, 311 + c), 5000)
        e = np.exp(-t / 0.75) * (1 - np.exp(-t / 0.001))
        out[:, c] = (m * 0.4 + nz * 0.7) * e
    out = width(out, 0.55)
    out = lp(out, 14000)
    return norm(fade(out, 0, 0.4))


def shaker():
    """Shaker: a soft swish of high noise, a slow-ish attack so it sits behind the hats."""
    n = n_of(0.16)
    t = secs(n)
    e = (1 - np.exp(-t / 0.012)) * np.exp(-t / 0.035)
    x = bp(noise(n, 321), 6000, 14000) * e
    return norm(fade(stereo(x) * [1.0, 0.9], 0, 0.03))


def tom(f0, seed):
    n = n_of(0.6)
    t = secs(n)
    f = f0 * (1 + 0.35 * np.exp(-t / 0.05))
    x = np.sin(2 * np.pi * phase(f, n)) * np.exp(-t / 0.2) * (1 - np.exp(-t / 0.0005))
    x += lp(noise(n, seed), 3000) * np.exp(-t / 0.006) * 0.25
    x = drive(x, 1.4)
    return norm(fade(x, 0, 0.08))


def tom_lo():
    """Low tom, about 90 Hz, with the machine's swoop down."""
    return tom(90, 331)


def tom_mid():
    """Mid tom, about 130 Hz."""
    return tom(130, 341)


def tom_hi():
    """High tom, about 185 Hz."""
    return tom(185, 351)


def cowbell():
    """Cowbell: two square tones at about 540 and 800 Hz through a band-pass, short."""
    n = n_of(0.35)
    t = secs(n)
    x = square(540, n) + square(800, n)
    x = bp(x, 450, 4000) * (np.exp(-t / 0.02) * 0.6 + np.exp(-t / 0.12) * 0.4)
    return norm(fade(x, 0, 0.04))


ROWS = [
    ("kick", kick, {}),
    ("kick-long", kick_long, {}),
    ("clap", clap, {}),
    ("snare", snare, {}),
    ("rim", rim, {}),
    ("hat", hat, {"choke": "hat"}),
    ("open-hat", open_hat, {"choke": "hat"}),
    ("ride", ride, {}),
    ("crash", crash, {}),
    ("shaker", shaker, {}),
    ("tom-lo", tom_lo, {}),
    ("tom-mid", tom_mid, {}),
    ("tom-hi", tom_hi, {}),
    ("cowbell", cowbell, {}),
]

# Rough levels so the kit played at full strength sits together before any mixing.
GAIN = {"hat": -7, "open-hat": -8, "shaker": -10, "ride": -9, "crash": -7, "rim": -5, "cowbell": -8,
        "tom-lo": -3, "tom-mid": -3, "tom-hi": -3, "clap": -1}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    rows = {}
    report = "--report" in sys.argv
    for name, fn, extra in ROWS:
        x = norm(fn())
        write_wav24(OUT / f"{name}.wav", x.astype(np.float64))
        row = {"file": f"{name}.wav"}
        if name in GAIN:
            row["gain_db"] = GAIN[name]
        row.update(extra)
        rows[name] = row
        if report:
            print(f"{name:10} {describe(x)}")
    kit = {"id": "house", "name": "House", "description": "A drum machine for house, garage and techno: round kick, clap, snare, metallic hats and ride, rim, shaker, toms, cowbell, crash. Made in tools/make_house_kit.py (CC0).", "rows": rows}
    (OUT / "kit.json").write_text(json.dumps(kit, indent=1) + "\n")
    print(f"wrote {len(rows)} sounds to {OUT}")


if __name__ == "__main__":
    main()
