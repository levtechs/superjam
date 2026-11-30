#!/usr/bin/env python3
"""Compares two WAVs (block off, block on) the way a listener switching a block would hear them: matched in
loudness (plain RMS), then the level per octave band, crest factor, width and the difference signal.

    python3 tools/exp/block_strength_wav.py OFF.wav ON.wav
"""
import sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt

OCT = [63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]


def load(p):
    sr, x = wavfile.read(p)
    x = x.astype(np.float64)
    if x.dtype.kind == "i" or np.abs(x).max() > 2:
        x /= 32768.0
    if x.ndim == 1:
        x = np.stack([x, x], 1)
    return sr, x


def db(v):
    return 20 * np.log10(max(v, 1e-12))


def rms(x):
    return float(np.sqrt(np.mean(np.square(x))))


def compare(off_p, on_p):
    sr, a = load(off_p)
    _, b = load(on_p)
    n = min(len(a), len(b))
    a, b = a[:n], b[:n]
    gain = rms(a) / max(rms(b), 1e-12)
    level = -db(gain)
    b = b * gain
    ma, mb = a.mean(1), b.mean(1)
    bands = {}
    for f in OCT:
        if f * 1.41 >= sr / 2:
            continue
        sos = butter(2, [f / 1.41, f * 1.41], btype="band", fs=sr, output="sos")
        bands[f] = db(rms(sosfilt(sos, mb))) - db(rms(sosfilt(sos, ma)))
    crest = lambda m: db(np.abs(m).max()) - db(rms(m))
    width = lambda x: rms(x[:, 0] - x[:, 1]) / max(rms(x[:, 0] + x[:, 1]), 1e-12)
    return {
        "level_db": level,
        "bands_db": bands,
        "crest_db": crest(mb) - crest(ma),
        "width": width(b) - width(a),
        "diff_db": db(rms(b - a)) - db(rms(a)),
    }


if __name__ == "__main__":
    r = compare(sys.argv[1], sys.argv[2])
    print(f"loudness before matching {r['level_db']:+.1f} dB, crest {r['crest_db']:+.1f} dB, width {r['width']:+.2f}, difference {r['diff_db']:+.1f} dB")
    print("octaves: " + "  ".join(f"{f if f < 1000 else str(f // 1000) + 'k'} {v:+.1f}" for f, v in r["bands_db"].items()))
