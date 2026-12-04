"""superjam: write a SuperJam song as code.

Your script places notes, hits, recordings and changes over time; SuperJam keeps them as real, editable things in
the project (tracks, clips, curves) and makes the sound. Nothing here makes audio. Run scripts with

    sj run build.py            # sets the project (SJ_SESSION) and finds this package

Read README.md beside this file for the whole API.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import wave
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path
from typing import Iterable, Iterator

TPQ = 960
__all__ = ["open", "at", "bars", "beats", "fx", "kit", "sampler", "slices", "chord", "Pos", "Song", "Track", "Bus",
           "SuperJamError", "TPQ"]


class SuperJamError(Exception):
    """A mistake in the script, said in plain words, or SuperJam refusing the change."""


# ---------------------------------------------------------------- positions and lengths

_NOTE_LEN = re.compile(r"^\s*(\d+)\s*/\s*(\d+)\s*(\.|t)?\s*$")
_BAR_LEN = re.compile(r"^\s*(\d+(?:\.\d+)?)\s*bars?\s*$")


@dataclass(frozen=True)
class Dur:
    """A length that may depend on the section's meter: whole bars, beats, or ticks."""
    ticks: float = 0.0
    beats: float = 0.0
    bars: float = 0.0

    def __add__(self, o):
        o = _dur(o)
        return Dur(self.ticks + o.ticks, self.beats + o.beats, self.bars + o.bars)

    __radd__ = __add__

    def __mul__(self, k: float):
        return Dur(self.ticks * k, self.beats * k, self.bars * k)

    __rmul__ = __mul__

    def __neg__(self):
        return self * -1

    def resolve(self, meter) -> float:
        bar_t = meter[0] * TPQ * 4 / meter[1]
        beat_t = TPQ * 4 / meter[1]
        return self.ticks + self.beats * beat_t + self.bars * bar_t


def bars(n: float) -> Dur:
    """`n` whole bars of the section's meter."""
    return Dur(bars=n)


def beats(n: float) -> Dur:
    """`n` beats (quarter notes in 4/4, eighths in 6/8)."""
    return Dur(beats=n)


def _dur(x) -> Dur:
    """A length: a number of beats, "1/16", "1/8." (dotted), "1/8t" (triplet), "2 bars", or a Dur."""
    if isinstance(x, Dur):
        return x
    if isinstance(x, (int, float)):
        return Dur(beats=float(x))
    if isinstance(x, str):
        m = _NOTE_LEN.match(x)
        if m:
            t = TPQ * 4 * int(m.group(1)) / int(m.group(2))
            if m.group(3) == ".":
                t *= 1.5
            elif m.group(3) == "t":
                t *= 2 / 3
            return Dur(ticks=t)
        m = _BAR_LEN.match(x)
        if m:
            return Dur(bars=float(m.group(1)))
    raise SuperJamError(f"'{x}' is not a length: use beats (0.5), a note value ('1/16', '1/8.', '1/8t') or '2 bars'")


@dataclass(frozen=True)
class Pos:
    """A place in a section: bar and beat count from 1 (beat 1.5 is the 'and' of 1). Bar 0 is the bar before the
    section (a pickup). Add lengths to move: at("drop", 4, 4) + "1/16"."""
    section: str
    bar: float = 1
    beat: float = 1
    plus: Dur = Dur()

    def __add__(self, d):
        return Pos(self.section, self.bar, self.beat, self.plus + _dur(d))

    def __sub__(self, d):
        return Pos(self.section, self.bar, self.beat, self.plus + (-_dur(d)))

    def ticks(self, meter) -> int:
        bar_t = meter[0] * TPQ * 4 / meter[1]
        beat_t = TPQ * 4 / meter[1]
        return int(round((self.bar - 1) * bar_t + (self.beat - 1) * beat_t + self.plus.resolve(meter)))

    def __repr__(self):
        extra = "" if self.plus == Dur() else f" + {self.plus}"
        return f"at({self.section!r}, {self.bar:g}, {self.beat:g}){extra}"


def at(section: str, bar: float = 1, beat: float = 1) -> Pos:
    """The place in `section` at `bar` and `beat`, both counted from 1."""
    if not isinstance(section, str) or not section:
        raise SuperJamError("at() needs a section id first, like at('drop-1', 1, 1)")
    return Pos(section, bar, beat)


# ---------------------------------------------------------------- notes and chords

_NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
_KEY = re.compile(r"^([A-Ga-g])([#b]*)(-?\d+)$")


def _pitch(k) -> int | None:
    """MIDI number for 60, "C4" (middle C), "F#3", "Bb2"; None if it is not a pitch."""
    if isinstance(k, bool):
        return None
    if isinstance(k, int):
        if 0 <= k <= 127:
            return k
        raise SuperJamError(f"key {k} is outside 0-127")
    if isinstance(k, float) and k.is_integer():
        return _pitch(int(k))
    if isinstance(k, str):
        m = _KEY.match(k.strip())
        if m and m.group(1).isupper():
            n = (int(m.group(3)) + 1) * 12 + _NAMES[m.group(1).upper()] + m.group(2).count("#") - m.group(2).count("b")
            if 0 <= n <= 127:
                return n
    return None


_QUALITIES = {
    "": [0, 4, 7], "maj": [0, 4, 7], "m": [0, 3, 7], "min": [0, 3, 7], "-": [0, 3, 7], "5": [0, 7],
    "dim": [0, 3, 6], "aug": [0, 4, 8], "+": [0, 4, 8], "sus2": [0, 2, 7], "sus4": [0, 5, 7], "sus": [0, 5, 7],
    "6": [0, 4, 7, 9], "m6": [0, 3, 7, 9], "7": [0, 4, 7, 10], "maj7": [0, 4, 7, 11], "M7": [0, 4, 7, 11],
    "m7": [0, 3, 7, 10], "min7": [0, 3, 7, 10], "m7b5": [0, 3, 6, 10], "dim7": [0, 3, 6, 9], "9": [0, 4, 7, 10, 14],
    "maj9": [0, 4, 7, 11, 14], "m9": [0, 3, 7, 10, 14], "add9": [0, 4, 7, 14], "madd9": [0, 3, 7, 14],
    "11": [0, 4, 7, 10, 14, 17], "m11": [0, 3, 7, 10, 14, 17], "13": [0, 4, 7, 10, 14, 21], "7sus4": [0, 5, 7, 10],
}
_CHORD = re.compile(r"^([A-G])([#b]?)(.*?)(?:/([A-G][#b]?))?$")


def chord(name: str, octave: int = 4, bass: bool = False) -> list[int]:
    """MIDI notes of a chord name ("F#m7", "Dmaj7", "C#m/E", "E5"), root in `octave` (4 = middle C's octave).
    `bass=True` adds the root (or slash bass) an octave below."""
    m = _CHORD.match(name.strip())
    if not m or m.group(3) not in _QUALITIES:
        raise SuperJamError(f"'{name}' is not a chord I know: write it like C, Am, F#m7, Dmaj7, Bb7sus4, C#m/E, E5")
    root = _NAMES[m.group(1)] + {"#": 1, "b": -1, "": 0}[m.group(2)]
    base = (octave + 1) * 12 + root
    notes = [base + i for i in _QUALITIES[m.group(3)]]
    if m.group(4):
        b = _pitch(m.group(4) + str(octave - 1))
        notes = [b] + notes
    elif bass:
        notes = [base - 12] + notes
    return notes


# ---------------------------------------------------------------- blocks and sounds

def fx(block: str, slider: float | None = None, name: str | None = None, bypass: bool = False, **options) -> dict:
    """A block for a track's or bus's chain: a library block id, its slider (0..1, or -1..1 for two-sided ones) and
    options by id. `name` lets curves address it (`fx:<name>`) when the same block is used twice."""
    d = {"block": block}
    if name:
        d["name"] = name
    if slider is not None:
        d["slider"] = float(slider)
    if options:
        d["options"] = {k: float(v) for k, v in options.items()}
    if bypass:
        d["bypass"] = True
    return d


_LIB: dict[str, dict] = {"kits": {}, "samplers": {}}


def _file(f) -> str:
    if isinstance(f, str) and f.startswith("store:"):
        return f                         # already in the shared library's store
    p = Path(f).expanduser()
    if not p.is_absolute():
        p = Path.cwd() / p
    if not p.exists():
        raise SuperJamError(f"{p} does not exist")
    if p.suffix.lower().lstrip(".") in _CONVERTS:
        return str(p.resolve())          # SuperJam converts it into the library store when the change goes in
    with p.open("rb") as fh:
        head = fh.read(12)
    if head[:4] not in (b"RIFF", b"RF64") or head[8:12] != b"WAVE":
        raise SuperJamError(f"{p.name} is not a WAV file or a kind SuperJam converts (MP3, M4A, AAC, AIFF, FLAC, "
                            f"CAF). Convert it first, e.g. `afconvert -f WAVE -d LEI24 '{p.name}' '{p.stem}.wav'`")
    return str(p.resolve())


_CONVERTS = {"mp3", "m4a", "aac", "aif", "aiff", "aifc", "flac", "caf", "mp4", "m4r"}


def _dir(f, what: str) -> str:
    p = Path(f).expanduser()
    if not p.is_absolute():
        p = Path.cwd() / p
    if not p.exists():
        raise SuperJamError(f"{what} {p} does not exist")
    return str(p.resolve())


def kit(id: str, rows: dict | None = None, folder=None, **more) -> str:
    """A kit of one-shot sounds played as recorded, one named row each. A row is a file, or a dict with `file` and
    any of `gain_db`, `pan`, `semitones`, `choke` (a group name: rows in it cut each other off), `alt` (more files
    for round robins), `start_s`/`len_s` (a cut of the file), `vel_amount` (0 ignores velocity).

        drums = sj.kit("hits", kick="sounds/kick.wav", clap={"file": "sounds/clap.wav", "gain_db": -2})
        song.track("Drums", sound=drums)

    `folder`: a downloaded kit, one row per sound file, named from the file name ("Kick 01.wav" -> kick-01); rows
    given as well change those rows (`sj.kit("808", folder="~/Downloads/808", kick={"file": ..., "gain_db": -3})`).

    Returns the sound name ("kit:hits"). The kit goes into the project's library right away (not into a draft)."""
    r = dict(rows or {})
    r.update(more)
    if folder is not None and not r:
        _LIB["kits"][id] = {"id": id, "folder": _dir(folder, "kit folder")}
        return f"kit:{id}"
    if not r:
        raise SuperJamError(f"kit '{id}' needs at least one row: kit('{id}', kick='kick.wav')")
    out = {}
    for name, v in r.items():
        row = {"file": v} if isinstance(v, (str, Path)) else dict(v)
        if "file" not in row:
            raise SuperJamError(f"kit '{id}' row '{name}' needs a file")
        row["file"] = _file(row["file"])
        if "alt" in row:
            row["alt"] = [_file(a) for a in row["alt"]]
        out[name.replace("_", "-")] = row
    _LIB["kits"][id] = {"id": id, "rows": out}
    if folder is not None:
        _LIB["kits"][id]["folder"] = _dir(folder, "kit folder")
    return f"kit:{id}"


def sampler(id: str, file=None, root="C4", zones: list | None = None, release_s: float | None = None,
            attack_s: float = 0.0, oneshot: bool = False, sfz=None, folder=None) -> str:
    """A pitched instrument from recordings: one `file` with its `root` note, or `zones` of dicts with `file`,
    `root`, `lo`, `hi` (key range), `vel_lo`, `vel_hi`, `gain_db`, `start_s`, `len_s`. Returns "sampler:<id>".

    A downloaded instrument: `sfz="~/Downloads/Piano/piano.sfz"` (its regions become zones), or `folder=` sound
    files named by their note ("C4.wav", "Piano A#3 v80.wav" with v80 a velocity layer, "60.wav")."""
    if sfz is not None or folder is not None:
        d = {"id": id}
        if sfz is not None:
            d["sfz"] = _dir(sfz, "SFZ file")
        else:
            d["folder"] = _dir(folder, "sampler folder")
        if release_s is not None:
            d["release_s"] = release_s
        if attack_s:
            d["attack_s"] = attack_s
        if oneshot:
            d["oneshot"] = True
        _LIB["samplers"][id] = d
        return f"sampler:{id}"
    if release_s is None:
        release_s = 0.08
    zs = []
    if file is not None:
        zs.append({"file": file, "root": root})
    zs += list(zones or [])
    if not zs:
        raise SuperJamError(f"sampler '{id}' needs a file or zones")
    out = []
    for z in zs:
        z = dict(z)
        z["file"] = _file(z["file"])
        r = _pitch(z.get("root", "C4"))
        if r is None:
            raise SuperJamError(f"sampler '{id}': root '{z.get('root')}' is not a note like C4")
        z["root"] = r
        for k in ("lo", "hi"):
            if k in z:
                p = _pitch(z[k])
                if p is None:
                    raise SuperJamError(f"sampler '{id}': {k} '{z[k]}' is not a note")
                z[k] = p
        out.append(z)
    d = {"id": id, "zones": out, "release_s": release_s}
    if attack_s:
        d["attack_s"] = attack_s
    if oneshot:
        d["oneshot"] = True
    _LIB["samplers"][id] = d
    return f"sampler:{id}"


def slices(id: str, file, cuts: Iterable) -> str:
    """Cut one recording into a kit: `cuts` are (start_s, end_s, row_name) or (start_s, end_s) (rows named s1, s2,
    ...). Each cut becomes a row you play with hits, so vocal chops and stutters stay editable. Returns "kit:<id>"."""
    f = _file(file)
    rows = {}
    for i, c in enumerate(cuts, 1):
        c = list(c)
        if len(c) < 2 or c[1] <= c[0]:
            raise SuperJamError(f"slices '{id}': cut {i} needs a start and a later end in seconds")
        name = str(c[2]) if len(c) > 2 else f"s{i}"
        if name in rows:
            name = f"{name}-{i}"
        rows[name] = {"file": f, "start_s": float(c[0]), "len_s": float(c[1] - c[0])}
    if not rows:
        raise SuperJamError(f"slices '{id}' has no cuts")
    _LIB["kits"][id] = {"id": id, "rows": rows}
    return f"kit:{id}"


def sound(row: str, code: str, length: float = 1.0, kit: str = "sounds", name: str | None = None,
          **controls) -> str:
    """Make a one-shot sound of your own (a zap, a riser, an impact, your own kick) from a Faust program and add it
    to a kit of this project as `row`. The program has no pitch and no input; `gate` is a trigger (1 for the first
    10 ms: start envelopes with en.ar(attack, decay, gate)); a `length` control gets `length` seconds. Keyword
    arguments set the program's other controls, so one program makes several rows. Checked before it is kept (it
    sounds, ends within `length`, no DC offset, peak under -0.3 dBFS); a failed check raises with the reason.
    get_guide("Making instruments") has starting programs.

        fx = sj.sound("zap", ZAP, length=0.6)              # "kit:sounds"
        sj.sound("boom-low", BOOM, length=1.5, tune=40)
        song.track("FX", sound=fx).pattern("drop", "x... ....", "zap")

    Returns the kit's sound name ("kit:sounds"). It is made at once (not part of the song draft); making the same
    row again replaces it. Do not also define a kit of the same id with `sj.kit`: that would replace it."""
    if kit in _LIB["kits"]:
        raise SuperJamError(f"sound '{row}': kit '{kit}' is also made with sj.kit or sj.slices; give sj.sound another kit")
    args = {"name": name or row, "row": row, "code": code, "length": float(length), "kit": kit}
    if controls:
        args["controls"] = {k: float(v) for k, v in controls.items()}
    if not _dry():
        out = _call("create_sound", args)
        print(out.splitlines()[0] if out else f"sound {row} made")
    return f"kit:{kit}"


# ---------------------------------------------------------------- talking to SuperJam

def _sj_bin() -> str | None:
    b = os.environ.get("SJ_BIN")
    if b and Path(b).exists():
        return b
    return shutil.which("sj")


def _call(tool: str, args: dict) -> str:
    b = _sj_bin()
    if not b:
        raise SuperJamError("the sj program was not found; run the script with `sj run script.py`")
    r = subprocess.run([b, "call", tool, json.dumps(args)], capture_output=True, text=True)
    out = (r.stdout or "") + (r.stderr or "")
    if r.returncode != 0:
        raise SuperJamError(f"{tool}: {out.strip()}")
    return out.strip()


def _dry() -> bool:
    """Nothing is saved: a test run (`sj run --dry`, SJ_DRY=1) or no project at all."""
    return os.environ.get("SJ_DRY") == "1" or not _project()


def _project() -> bool:
    """There is a song to read (a test run still reads it and has SuperJam check each change)."""
    return bool(os.environ.get("SJ_SESSION")) and bool(_sj_bin())


# ---------------------------------------------------------------- the song

class _CurveB:
    def __init__(self, owner, param):
        self.owner, self.param, self.pts, self.lfos = owner, param, [], []

    def point(self, pos: Pos, value: float, shape: str = "lin"):
        """A point at `pos`; `shape` says how the value moves on to the next point: step, lin or exp."""
        if shape not in ("step", "lin", "exp"):
            raise SuperJamError(f"curve shape is step, lin or exp, not '{shape}'")
        self.pts.append((pos, float(value), shape))
        return self

    def set(self, pos: Pos, value: float):
        """Jump to `value` at `pos` and hold it to the end of that section (later sections play the track's own
        setting unless they get points of their own)."""
        return self.point(pos, value, "step")

    def ramp(self, start: Pos, end: Pos, frm: float, to: float, shape: str = "lin"):
        """Move from `frm` at `start` to `to` at `end` (may cross sections, following the song order). Use exp for
        frequencies (cutoff); lin for dB levels."""
        self.pts.append((start, float(frm), shape))
        self.pts.append((end, float(to), "step"))
        return self

    def lfo(self, start: Pos, end: Pos, every="1/8", shape: str = "tri", lo: float = 0.0, hi: float = 1.0,
            phase: float = 0.0):
        """Wobble between `lo` and `hi` from `start` to `end`, one cycle every `every` (a length: '1/16', '1/8t',
        '1 bar', beats), in time with the song: cycles count from each section's start. `shape`: sine, tri,
        saw (falls), ramp (rises) or square. `phase` (0..1) moves where the cycle starts. Inside it, it wins over
        points; may cross sections like ramp."""
        if shape not in ("sine", "tri", "saw", "ramp", "square"):
            raise SuperJamError(f"lfo shape is sine, tri, saw, ramp or square, not '{shape}'")
        if not 0.0 <= float(phase) <= 1.0:
            raise SuperJamError(f"lfo phase runs from 0 to 1, not {phase}")
        self.lfos.append((start, end, _dur(every), shape, float(lo), float(hi), float(phase)))
        return self


def _named_apart(chain: list) -> list:
    """Blocks used twice in one chain get names ('bell', 'bell 2') so curves can tell them apart."""
    seen: set = set()
    out = []
    for b in chain:
        b = dict(b)
        label = b.get("name") or b["block"]
        if label in seen:
            n = 2
            while f"{b['block']} {n}" in seen:
                n += 1
            label = b["name"] = f"{b['block']} {n}"
        seen.add(label)
        out.append(b)
    return out


class _Owner:
    """What tracks and buses share: blocks, sends, curves, ducking."""

    def fx(self, block: str, slider: float | None = None, name: str | None = None, **options):
        """Add a block to the chain (in order). See sj.fx(). The same block twice: the second is called
        '<block> 2' (curves say 'fx:bell 2.freq') unless you give it a name."""
        self._fx.append(fx(block, slider, name, **options))
        self._fx = _named_apart(self._fx)
        self._set["fx"] = self._fx
        return self

    def _chain(self, k, v) -> bool:
        """`fx=[...]` replaces the whole chain, `sends={bus: db}` all sends."""
        if k == "fx":
            self._fx = _named_apart([b if isinstance(b, dict) else fx(b) for b in v])
            self._set["fx"] = self._fx
        elif k == "sends":
            self._sends = {b: float(d) for b, d in dict(v).items()}
            self._set["sends"] = self._sends
        else:
            return False
        return True

    def send(self, bus: str, db: float):
        self._sends[bus] = float(db)
        self._set["sends"] = self._sends
        return self

    def duck(self, by: str, depth: float = 0.7, release=0.5):
        """Dip under each hit of track `by` (sidechain): `depth` 0..1, back up over `release` (beats or '1/8')."""
        rel = _dur(release)
        if rel.ticks or rel.bars:
            rel = Dur(beats=rel.resolve((4, 4)) / TPQ)
        self._set["duck"] = {"by": by, "depth": float(depth), "release": rel.beats}
        return self

    def curve(self, param: str) -> _CurveB:
        """A setting that moves over time: 'level' (dB), 'pan' (-1..1), 'send:<bus>' (dB), 'fx:<block>' (its
        slider), 'fx:<block>.<option>' (an option, in its unit) or 'sound:<control>' (an instrument control,
        e.g. 'sound:cutoff'). Inside a section with a curve the curve rules; elsewhere the plain setting holds."""
        # Asking twice for the same setting gives the same curve, so two ramps in one section become one curve.
        for c in self._curves:
            if c.param == param:
                return c
        c = _CurveB(self, param)
        self._curves.append(c)
        return c


def _feel_rand(track, section, clip, at, key):
    """Two numbers from -1 to 1 that depend only on the note's track, section, clip, place and key."""
    h = hashlib.blake2b(f"{track}|{section}|{clip}|{at}|{key}".encode(), digest_size=8).digest()
    a, b = int.from_bytes(h[:4], "little"), int.from_bytes(h[4:], "little")
    return a / 0x7FFFFFFF - 1.0, b / 0x7FFFFFFF - 1.0


class Track(_Owner):
    def __init__(self, song: "Song", name: str):
        self.song, self.name = song, name
        self._set: dict = {}
        self._fx: list = []
        self._sends: dict = {}
        self._curves: list[_CurveB] = []
        self._notes: dict[tuple, list] = {}   # (section, clip) -> [(Pos, len, key, vel, glide)]
        self._audio: dict[tuple, dict] = {}   # (section, clip) -> dict with Pos
        self._clip_sound: dict[tuple, str] = {}
        self._cleared: set[str] = set()
        self._auto: dict[str, int] = {}
        self._feel: dict | None = None

    def feel(self, vary: float = 0.08, loose: float = 0.0, rows=None):
        """Makes the track sound played instead of pasted: every note's velocity moves by up to `vary` (0.08 = 8%) and
        its start by up to `loose` milliseconds, early or late. Only `rows` (kit rows or note names) when given.
        The changes are the same on every run (they come from the track, section, place and key), so re-running
        your script does not change the notes. Hats, shakers, claps and played parts want it; a club kick usually
        stays steady. Give hat and clap rows 2-4 recordings (`alt` in sj.kit) as well.

            hats.feel(vary=0.12, loose=4)
            drums.feel(vary=0.1, rows=["hat", "open-hat", "clap"])"""
        if not 0 <= vary <= 0.5:
            raise SuperJamError(f"track '{self.name}': feel vary runs from 0 to 0.5 (got {vary})")
        if not 0 <= loose <= 30:
            raise SuperJamError(f"track '{self.name}': feel loose runs from 0 to 30 ms (got {loose})")
        self._feel = {"vary": float(vary), "loose": float(loose), "rows": None if rows is None else {str(r) for r in rows}}
        return self

    def set(self, **settings):
        """Change settings: sound, role, out, level_db, pan, mute, solo, color, rename; fx=[...] replaces the chain,
        sends={bus: db} all sends; mics={"snare": -3, "room": -6} sets kit:naked-drums' microphone levels in dB."""
        for k, v in settings.items():
            if self._chain(k, v):
                continue
            if k not in ("sound", "role", "out", "level_db", "pan", "mute", "solo", "color", "rename", "mics"):
                raise SuperJamError(f"track '{self.name}': no setting '{k}' (sound, role, out, level_db, pan, mute, "
                                    "solo, color, rename, mics, fx, sends)")
            self._set[k] = v
        return self

    # -- notes
    def note(self, pos: Pos, key, len="1/16", vel: int = 100, glide=None, clip: str = "main"):
        """One note: `key` is a MIDI number or a name like 'F#3' (C4 = middle C); for kits, a row name."""
        if not isinstance(pos, Pos):
            raise SuperJamError(f"track '{self.name}': a note's place is sj.at(section, bar, beat), not {pos!r}")
        self._notes.setdefault((pos.section, clip), []).append((pos, _dur(len), key, int(vel),
                                                                _dur(glide) if glide else None))
        return self

    def hit(self, pos: Pos, row: str, vel: int = 100, len="1/16", clip: str = "main"):
        """One hit of a kit row ('kick', 'clap', a slice name)."""
        return self.note(pos, row, len, vel, None, clip)

    def chord(self, pos: Pos, name: str, len="1/4", vel: int = 90, octave: int = 4, bass: bool = False,
              clip: str = "main", strum=None):
        """All notes of a chord name at once; `strum` ('1/64') spreads them upward."""
        s = _dur(strum) if strum else None
        for i, k in enumerate(chord(name, octave, bass)):
            self.note(pos + (s * i if s else Dur()), k, len, vel, None, clip)
        return self

    def notes(self, section: str, text: str, clip: str = "main"):
        """Notes as text, comma or newline separated: 'BAR.BEAT KEY LEN VEL', e.g. '1.1 C4 1/4 90, 1.2.5 kick 1/16 110'.
        BAR.BEAT may be '3.2' or '3.2.5' (the 'and' of beat 2) and LEN a note value or beats."""
        for item in re.split(r"[,\n;]", text):
            item = item.strip()
            if not item:
                continue
            parts = item.split()
            if len(parts) < 2:
                raise SuperJamError(f"'{item}': write 'BAR.BEAT KEY [LEN] [VEL]'")
            bb = parts[0].split(".")
            try:
                bar = float(bb[0])
                beat = float(bb[1]) if len(bb) > 1 else 1.0
                if len(bb) > 2:
                    beat += float("0." + bb[2])
            except ValueError:
                raise SuperJamError(f"'{parts[0]}' is not BAR.BEAT like 3.2 or 3.2.5")
            ln = parts[2] if len(parts) > 2 else "1/16"
            try:
                ln = float(ln)
            except ValueError:
                pass
            vel = int(parts[3]) if len(parts) > 3 else 100
            self.note(at(section, bar, beat), parts[1], ln, vel, None, clip)
        return self

    def pattern(self, section: str, steps: str, key="kick", step="1/16", vel: int = 100, accent: int = 120,
                bars: Iterable[int] | None = None, len=None, clip: str = "main"):
        """A step pattern repeated over the section's bars (or `bars`): 'x' a hit, 'X' an accent, '.' or '-' rest,
        a digit 1-9 a hit at that tenth of 127. Spaces and '|' are ignored. The pattern starts again each time it
        runs out: 'x...' with step '1/16' is four-on-the-floor in 4/4. It sets that row (`key`) in those bars:
        hits of the same row this script placed there before are replaced, other rows stay.

            kick.pattern("drop", "x... x... x... x...", "kick")
            hats.pattern("drop", ".x.x .x.x .x.x .x.x", "hat", vel=70)"""
        s = [c for c in steps if c not in " |"]
        if not s or any(c not in "xX.-123456789" for c in s):
            raise SuperJamError(f"pattern '{steps}': use x, X, . or - and digits 1-9")
        sec = self.song._sec(section)
        meter = sec["meter"]
        bar_t = meter[0] * TPQ * 4 / meter[1]
        st = _dur(step).resolve(meter)
        ln = _dur(len) if len else _dur(step)
        which = list(bars) if bars is not None else list(range(1, int(sec["bars"]) + 1))
        n = int(round(bar_t / st))
        old = self._notes.get((section, clip))
        if old:
            bars_set = {int(b) for b in which}
            old[:] = [e for e in old if not (str(e[2]) == str(key) and int(e[0].bar) in bars_set)]
        i = 0
        for b in which:
            for j in range(n):
                c = s[i % len_(s)]
                i += 1
                if c in ".-":
                    continue
                v = accent if c == "X" else (vel if c == "x" else max(1, round(int(c) * 127 / 10)))
                self.note(Pos(section, b, 1, Dur(ticks=j * st)), key, ln, v, None, clip)
            if steps_restart_each_bar(s, n):
                i = 0
        return self

    # -- recordings
    def audio(self, pos: Pos, file, start: float = 0.0, length: float | None = None, gain_db: float = 0.0,
              fade_in: float | None = None, fade_out: float | None = None, semitones: float = 0.0,
              bpm: float | None = None, reverse: bool = False, speed=None, loop_bars: float | None = None,
              made_by: str = "", clip: str | None = None):
        """A piece of a recording at `pos`: from `start` s lasting `length` s (None = to the end). Fades in seconds
        (None = a 5 ms click guard, 0 = none). `semitones` moves pitch and keeps length; `bpm` is the tempo it was
        played at, stretched to the section's tempo; `speed` (from, to) changes speed and pitch together (1, 0 is a
        tape stop); `loop_bars` repeats it. `made_by` says how a file you rendered yourself was made."""
        if not isinstance(pos, Pos):
            raise SuperJamError(f"track '{self.name}': audio's place is sj.at(section, bar, beat), not {pos!r}")
        f = _file(file)
        if clip is None:
            stem = re.sub(r"[^a-z0-9]+", "-", Path(f).stem.lower()).strip("-") or "audio"
            k = (pos.section, stem)
            self._auto[k] = self._auto.get(k, 0) + 1
            clip = stem if self._auto[k] == 1 else f"{stem}-{self._auto[k]}"
        d = {"pos": pos, "file": f, "src_start_s": float(start), "len_s": length, "gain_db": gain_db,
             "fade_in_s": fade_in, "fade_out_s": fade_out, "semitones": semitones, "played_bpm": bpm,
             "reverse": reverse, "speed": list(speed) if speed else None, "loop_bars": loop_bars, "made_by": made_by}
        if (pos.section, clip) in self._audio:
            raise SuperJamError(f"track '{self.name}' already has clip '{clip}' in '{pos.section}': give another clip=")
        self._audio[(pos.section, clip)] = d
        return self

    def clear(self, section: str, curves: bool = False):
        """Make this track empty in `section` (when nothing else is placed there by this script)."""
        self._cleared.add(section)
        if curves:
            self._cleared.add("curves:" + section)
        return self

    def clip_sound(self, section: str, clip: str, sound: str):
        """Play one clip with another sound than the track's."""
        self._clip_sound[(section, clip)] = sound
        return self


def len_(x):
    return len(x)


def steps_restart_each_bar(s, n):
    # A pattern as long as a bar or shorter that divides it restarts each bar; longer patterns run on.
    return len(s) <= n and n % len(s) == 0


class Bus(_Owner):
    def __init__(self, song: "Song", name: str):
        self.song, self.name = song, name
        self._set: dict = {}
        self._fx: list = []
        self._sends: dict = {}
        self._curves: list[_CurveB] = []

    def set(self, **settings):
        for k, v in settings.items():
            if self._chain(k, v):
                continue
            if k not in ("level_db", "pan", "out", "mute"):
                raise SuperJamError(f"bus '{self.name}': no setting '{k}' (level_db, pan, out, mute, fx, sends)")
            self._set[k] = v
        return self


class _Order(list):
    """The play order as a list that can also be called: song.order("intro", "drop") sets it."""

    def __init__(self, song, ids):
        super().__init__(ids)
        self._song = song

    def __call__(self, *ids):
        if len(ids) == 1 and isinstance(ids[0], (list, tuple)):
            ids = tuple(ids[0])
        self._song.order = list(ids)
        return self._song


class Song:
    def __init__(self, state: dict, whole_song: bool, as_: str):
        self._state = state
        self.whole_song = whole_song
        self.as_ = as_
        self._sections: dict[str, dict] = {s["id"]: dict(s) for s in state.get("sections", [])}
        self._defined: list[str] = []
        self._order: list[str] | None = None
        self._song: dict = {}
        self._tracks: dict[str, Track] = {}
        self._buses: dict[str, Bus] = {}
        self._removed = {"tracks": [], "buses": [], "sections": []}
        self._master: dict = {}
        self.existing_tracks = [t["name"] for t in state.get("tracks", [])]

    # -- song settings
    def set(self, **kw):
        """Song settings: title, key ('F# major'), style, ending ('ring', 'stop', 'fade')."""
        for k, v in kw.items():
            if k in ("tempo", "bpm", "bars", "meter", "chords"):
                raise SuperJamError(f"{k} belongs to a section: song.section('drop', {k}=...). Song settings: title, key, style, ending")
            if k not in ("title", "key", "style", "ending"):
                raise SuperJamError(f"no song setting '{k}' (title, key, style, ending)")
            self._song[k] = v
        return self

    @property
    def order(self):
        """The play order. Set it (`song.order = ["intro", "drop"]`) or call it (`song.order("intro", "drop")`)."""
        return _Order(self, self._order if self._order is not None else list(self._state.get("order", [])))

    @order.setter
    def order(self, ids):
        self._order = list(ids)

    def section(self, id: str, bars: int | None = None, tempo: float | None = None, meter=None, chords: str | None = None):
        """Make or change a section: `bars`, `tempo` (bpm), `meter` (4, 4), `chords` ('F#m D | C#m C#m' or one per
        bar). Sections play in `song.order`; a repeat plays the same content."""
        if not re.match(r"^[a-z0-9][a-z0-9-]*$", id):
            raise SuperJamError(f"section id '{id}': use lowercase letters, digits and dashes, like 'drop-1'")
        s = self._sections.get(id, {"id": id, "bars": 4, "tempo": 120.0, "meter": [4, 4], "chords": ""})
        if bars is not None:
            s["bars"] = int(bars)
        if tempo is not None:
            s["tempo"] = float(tempo)
        if meter is not None:
            s["meter"] = list(meter)
        if chords is not None:
            s["chords"] = chords
            if "|" not in chords and len(chords.split()) > 1 and s["bars"] > 1:
                print(f"note: section '{id}' chords '{chords}' have no '|', so all {len(chords.split())} play in "
                      f"every bar; write '{' | '.join(chords.split())}' for one chord per bar", file=sys.stderr)
        s["_given"] = True
        self._sections[id] = s
        if id not in self._defined:
            self._defined.append(id)
        return s

    def _sec(self, id: str) -> dict:
        s = self._sections.get(id)
        if s is None:
            have = ", ".join(self._sections) or "none yet"
            raise SuperJamError(f"no section '{id}' (sections: {have}); make it with song.section('{id}', bars=..)")
        s.setdefault("meter", [4, 4])
        return s

    def bars(self, section: str) -> range:
        """1 .. the section's bar count, for `for b in song.bars('drop')`."""
        return range(1, int(self._sec(section)["bars"]) + 1)

    def grid(self, section: str, step="1/16", bars: Iterable[int] | None = None) -> Iterator[Pos]:
        """Every `step` through the section (or the given bars), as places."""
        sec = self._sec(section)
        bar_t = sec["meter"][0] * TPQ * 4 / sec["meter"][1]
        st = _dur(step).resolve(sec["meter"])
        for b in (bars if bars is not None else self.bars(section)):
            t = 0.0
            while t < bar_t - 1e-6:
                yield Pos(section, b, 1, Dur(ticks=t))
                t += st

    def chords_of(self, section: str) -> list[tuple[Pos, str]]:
        """The section's chords with where each starts, read the way SuperJam reads them: bars split by '|', the
        chords in a bar share it evenly, '.' holds the chord before, '%' repeats the bar before, and fewer bars than
        the section repeat. ('F#m D C#m C#m' without bars is four chords in every bar.)"""
        sec = self._sec(section)
        text = sec.get("chords", "").strip()
        if not text:
            return []
        written = []
        for bar in text.split("|"):
            bar = bar.strip()
            if not bar:
                continue
            if bar == "%":
                if not written:
                    raise SuperJamError(f"'{section}' chords: '%' repeats the bar before, so it cannot come first")
                written.append(list(written[-1]))
                continue
            written.append(bar.split())
        out = []
        beats_per_bar = sec["meter"][0]
        for b in range(int(sec["bars"])):
            slots = written[b % len(written)]
            for i, c in enumerate(slots):
                if c in (".", "-", "/"):
                    continue
                out.append((Pos(section, b + 1, 1 + i * beats_per_bar / len(slots)), c))
        return out

    # -- time in seconds (for lining up analysis of a recording)
    def _starts(self) -> list[tuple[str, float, float]]:
        """(section, start_s, length_s) for each place in the order."""
        t, out = 0.0, []
        for sid in self.order:
            s = self._sec(sid)
            m = s["meter"]
            ln = s["bars"] * m[0] * (4 / m[1]) * 60.0 / s["tempo"]
            out.append((sid, t, ln))
            t += ln
        return out

    def seconds(self, pos: Pos, nth: int = 0) -> float:
        """Where `pos` is in the song in seconds (its section's `nth` place in the order)."""
        hits = [x for x in self._starts() if x[0] == pos.section]
        if len(hits) <= nth:
            raise SuperJamError(f"section '{pos.section}' is not in the order {nth + 1} time(s)")
        s = self._sec(pos.section)
        return hits[nth][1] + pos.ticks(s["meter"]) / TPQ * 60.0 / s["tempo"]

    def place(self, seconds: float) -> Pos:
        """The place (section, bar, beat) that plays at `seconds` into the song."""
        for sid, t, ln in self._starts():
            if seconds < t + ln:
                s = self._sec(sid)
                ticks = (seconds - t) * s["tempo"] / 60.0 * TPQ
                return Pos(sid, 1, 1, Dur(ticks=ticks))
        raise SuperJamError(f"{seconds:.2f} s is past the end of the song")

    # -- tracks and buses
    def track(self, name: str, sound: str | None = None, role: str | None = None, out: str | None = None,
              level_db: float | None = None, pan: float | None = None, fx: list | None = None,
              color: str | None = None) -> Track:
        """Get or make the track called `name` (the same object every time). `sound`: a built-in instrument
        ('keys', 'supersaw', ...), 'custom:<id>', 'kit:<id>' (kit:club, kit:naked-drums or yours), 'sampler:<id>'.
        A track with only recordings needs no sound."""
        t = self._tracks.get(name)
        if t is None:
            t = self._tracks[name] = Track(self, name)
        for k, v in (("sound", sound), ("role", role), ("out", out), ("level_db", level_db), ("pan", pan),
                     ("color", color)):
            if v is not None:
                t._set[k] = v
        if fx is not None:
            t._fx = _named_apart([b if isinstance(b, dict) else globals()["fx"](b) for b in fx])
            t._set["fx"] = t._fx
        return t

    def bus(self, name: str, fx: list | None = None, level_db: float | None = None, out: str | None = None) -> Bus:
        """Get or make a bus: a return (put a reverb or delay on it and `send` to it) or a group (tracks `out` to it)."""
        b = self._buses.get(name)
        if b is None:
            b = self._buses[name] = Bus(self, name)
        if fx is not None:
            b._fx = _named_apart([x if isinstance(x, dict) else globals()["fx"](x) for x in fx])
            b._set["fx"] = b._fx
        if level_db is not None:
            b._set["level_db"] = level_db
        if out is not None:
            b._set["out"] = out
        return b

    def master(self, fx: list | None = None, level_db: float | None = None):
        """The master chain everything plays through (before SuperJam's safety limiter). `fx=` replaces the
        blocks an agent put there before; the person's own master blocks stay. level_db runs from -24 to 12."""
        if fx is not None:
            self._master["fx"] = _named_apart([x if isinstance(x, dict) else globals()["fx"](x) for x in fx])
        if level_db is not None:
            self._master["level_db"] = level_db

    def remove_track(self, name: str):
        self._removed["tracks"].append(name)

    def remove_bus(self, name: str):
        self._removed["buses"].append(name)

    def remove_section(self, id: str):
        self._removed["sections"].append(id)

    # -- building the change
    def _ticks(self, p: Pos, what: str) -> int:
        s = self._sec(p.section)
        t = p.ticks(s["meter"])
        bar_t = s["meter"][0] * TPQ * 4 // s["meter"][1]
        end = int(s["bars"]) * bar_t
        if t < -bar_t:
            raise SuperJamError(f"{what} at {p!r} is more than a bar before '{p.section}' starts")
        if t >= end:
            raise SuperJamError(f"{what} at {p!r} is past the end of '{p.section}' ({s['bars']} bars); "
                                f"put it in the next section")
        return t

    def _curves(self, owner: _Owner) -> dict:
        out: dict[str, list] = {}
        for c in owner._curves:
            self._curve_points(c, owner, out)
            for start, end, every, shape, lo, hi, phase in c.lfos:
                for sid, frm, to in self._spans(start, end):
                    s = self._sec(sid)
                    ev = int(round(every.resolve(s["meter"])))
                    if ev <= 0:
                        raise SuperJamError(f"lfo on '{c.param}' needs a cycle longer than 0")
                    lf = {"from": frm, "to": to, "every": ev, "shape": shape, "lo": lo, "hi": hi}
                    if phase:
                        lf["phase"] = phase
                    entry = next((x for x in out.get(sid, []) if x["param"] == c.param), None)
                    if entry is None:
                        entry = {"param": c.param, "points": []}
                        out.setdefault(sid, []).append(entry)
                    entry.setdefault("lfos", []).append(lf)
        return out

    def _spans(self, start: Pos, end: Pos) -> list:
        """(section, from tick, to tick) for each section a stretch from `start` to `end` covers."""
        if start.section == end.section or start.section not in self.order:
            a, b = self._ticks_edge(start), self._ticks_edge(end)
            if b <= a:
                raise SuperJamError(f"lfo from {start!r} to {end!r} ends before it starts")
            return [(start.section, a, b)]
        t0, t1 = self.seconds(start), self.seconds(end)
        if t1 <= t0:
            raise SuperJamError(f"lfo from {start!r} to {end!r} ends before it starts")
        out, seen = [], set()
        for sid, st, ln in self._starts():
            if st + ln <= t0 or st >= t1 or sid in seen:
                continue
            seen.add(sid)
            tps = self._sec(sid)["tempo"] / 60.0 * TPQ
            a = int(round(max(0.0, t0 - st) * tps))
            b = int(round((min(t1, st + ln) - st) * tps))
            if b > a:
                out.append((sid, a, b))
        return out

    def _curve_points(self, c, owner, out: dict):
        if not c.pts:
            return
        pts = sorted(c.pts, key=lambda q: self.seconds(q[0]) if q[0].section in self.order else 0.0)
        # A value that is set (a step) holds to the end of its own section only: a later section without points
        # plays the track's own setting. Only a moving point (lin/exp, as ramp() makes) reaches across sections.
        chains = [[pts[0]]]
        for q in pts[1:]:
            prev = chains[-1][-1]
            if prev[2] == "step" and q[0].section != prev[0].section:
                chains.append([q])
            else:
                chains[-1].append(q)
        for pts in chains:
            self._curve_chain(c, owner, pts, out)

    def _curve_chain(self, c, owner, pts: list, out: dict):
        secs = {p[0].section for p in pts}
        if len(secs) == 1:
            sid = pts[0][0].section
            out.setdefault(sid, []).append({"param": c.param, "points": [
                [self._ticks_edge(p[0]), p[1], p[2]] for p in sorted(pts, key=lambda q: self._ticks_edge(q[0]))]})
            return
        # Across sections: follow the song order from the first point to the last.
        abs_pts = [(self.seconds(p[0]), p[1], p[2]) for p in pts]
        t0, t1 = abs_pts[0][0], abs_pts[-1][0]
        for sid, st, ln in self._starts():
            if st + ln <= t0 or st >= t1:
                continue
            if any(x.get("param") == c.param for x in out.get(sid, [])):
                raise SuperJamError(f"curve '{c.param}' on '{owner.name}' crosses section '{sid}' twice (it "
                                    f"repeats in the order); a curve in a section applies to every repeat")
            s = self._sec(sid)
            tps = s["tempo"] / 60.0 * TPQ
            inside = [p for p in abs_pts if st <= p[0] < st + ln]
            plist = []
            if t0 < st:
                plist.append([0, _interp(abs_pts, st), _shape_at(abs_pts, st)])
            for a, v, sh in inside:
                plist.append([int(round((a - st) * tps)), v, sh])
            if t1 >= st + ln:
                end_t = int(round(ln * tps))
                plist.append([end_t, _interp(abs_pts, st + ln), "step"])
            out.setdefault(sid, []).append({"param": c.param, "points": plist})

    def _ticks_edge(self, p: Pos) -> int:
        # Curves may end exactly at the section's end.
        s = self._sec(p.section)
        t = p.ticks(s["meter"])
        bar_t = s["meter"][0] * TPQ * 4 // s["meter"][1]
        end = int(s["bars"]) * bar_t
        if t < 0 or t > end:
            raise SuperJamError(f"curve point at {p!r} is outside '{p.section}'")
        return t

    def change(self, note: str = "") -> dict:
        """The change as SuperJam's JSON (what submit() sends)."""
        ch: dict = {"format": "superjam-change/1", "as": self.as_, "note": note}
        script = sys.argv[0] if sys.argv and sys.argv[0] else ""
        if script:
            ch["script"] = str(Path(script).resolve())
        song = dict(self._song)
        order = self._order
        if order is None and self.whole_song:
            order = list(self._defined)
        if order is not None:
            for sid in order:
                self._sec(sid)
            song["order"] = order
        if song:
            ch["song"] = song
        ch["sections"] = [{k: v for k, v in s.items() if not k.startswith("_")}
                          for s in self._sections.values() if s.get("_given")]
        lib = {k: list(v.values()) for k, v in _LIB.items() if v}
        if lib:
            ch["library"] = lib
        if self._master:
            ch["master"] = dict(self._master)
        ch["buses"] = []
        for b in self._buses.values():
            d = {"name": b.name, **b._set}
            cv = self._curves(b)
            if self.whole_song:
                self._forget_old(self._old("buses", b.name), d, None, cv, _BUS_DEFAULTS)
            if cv:
                d["curves"] = cv
            ch["buses"].append(d)
        ch["tracks"] = []
        for t in self._tracks.values():
            d = {"name": t.name}
            d.update({k: v for k, v in t._set.items() if k != "rename"})
            if "rename" in t._set:
                d["rename"] = t._set["rename"]
            parts: dict[str, list] = {sid: [] for sid in t._cleared if not sid.startswith("curves:")}
            for (sid, cid), ns in t._notes.items():
                s = self._sec(sid)
                notes = []
                for pos, ln, key, vel, glide in ns:
                    k = _pitch(key)
                    if k is None:
                        if not isinstance(key, str) or not key:
                            raise SuperJamError(f"track '{t.name}': '{key}' is not a note or a kit row")
                        k = key
                    at = self._ticks(pos, f"note {key} on '{t.name}'")
                    if t._feel and (t._feel["rows"] is None or str(key) in t._feel["rows"]):
                        u1, u2 = _feel_rand(t.name, sid, cid, at, k)
                        vel = vel * (1 + t._feel["vary"] * u1)
                        if t._feel["loose"]:
                            at = max(0, at + int(round(t._feel["loose"] / 1000 * s["tempo"] / 60 * TPQ * u2)))
                    n = [at, max(1, int(round(ln.resolve(s["meter"])))), k, max(1, min(127, int(round(vel))))]
                    if glide:
                        n.append({"glide": int(round(glide.resolve(s["meter"])))})
                    notes.append(n)
                notes.sort(key=lambda n: (n[0], str(n[2])))
                c = {"kind": "notes", "id": cid, "notes": notes}
                if (sid, cid) in t._clip_sound:
                    c["sound"] = t._clip_sound[(sid, cid)]
                parts.setdefault(sid, []).append(c)
            for (sid, cid), a in t._audio.items():
                c = {"kind": "audio", "id": cid, "file": a["file"], "at": self._ticks(a["pos"], f"audio on '{t.name}'")}
                for k in ("src_start_s", "len_s", "gain_db", "fade_in_s", "fade_out_s", "semitones", "played_bpm",
                          "reverse", "speed", "loop_bars", "made_by"):
                    if a[k] not in (None, 0, 0.0, False, ""):
                        c[k] = a[k]
                if a["fade_in_s"] == 0:
                    c["fade_in_s"] = 0.0
                if a["fade_out_s"] == 0:
                    c["fade_out_s"] = 0.0
                parts.setdefault(sid, []).append(c)
            cv = self._curves(t)
            for sid in t._cleared:
                if sid.startswith("curves:"):
                    cv.setdefault(sid[7:], [])
            if self.whole_song:
                self._forget_old(self._old("tracks", t.name), d, parts, cv, _TRACK_DEFAULTS)
            if parts:
                d["parts"] = parts
            if cv:
                d["curves"] = cv
            ch["tracks"].append(d)
        if any(self._removed.values()):
            ch["remove"] = self._removed
        if self.whole_song:
            ch["replace_all"] = True
        return ch

    def _old(self, kind: str, name: str) -> dict:
        return next((x for x in self._state.get(kind, []) if x.get("name") == name), {})

    @staticmethod
    def _forget_old(old: dict, d: dict, parts: dict | None, cv: dict, defaults: dict):
        """whole_song: what the script no longer writes goes away. Sections the track played in before and the
        script leaves out are emptied, their curves too, and settings it does not give return to their defaults
        (no blocks, no sends, no ducking, level 0, not muted or soloed)."""
        if parts is not None:
            for sid in old.get("parts", []) or []:
                parts.setdefault(sid, [])
        for sid in old.get("curves", {}) or {}:
            cv.setdefault(sid, [])
        for k, v in defaults.items():
            if k not in d and old.get(k) not in (None, v, [] if isinstance(v, list) else None,
                                                 {} if isinstance(v, dict) else None):
                d[k] = v

    def summary(self, ch: dict | None = None) -> str:
        ch = ch or self.change()
        lines = []
        for t in ch["tracks"]:
            bits = []
            for sid, clips in t.get("parts", {}).items():
                n = sum(len(c.get("notes", [])) for c in clips)
                a = sum(1 for c in clips if c["kind"] == "audio")
                bits.append(f"{sid}: " + ", ".join(x for x in (f"{n} notes" if n else "", f"{a} audio" if a else "")
                                                    if x) if (n or a) else f"{sid}: empty")
            nc = sum(len(v) for v in t.get("curves", {}).values())
            lines.append(f"{t['name']}: " + "; ".join(bits) + (f"; {nc} curves" if nc else ""))
        return "\n".join(lines)

    def submit(self, note: str = "", out: str | None = None, over: list[str] | None = None) -> str:
        """Send everything this script placed to SuperJam as one change (one draft version, one undo). Returns
        (does not print) SuperJam's answer: what changed per track and section, warnings, and which of the person's
        own edits it kept (what they changed themselves stays theirs; your version of it is not written). `over`:
        paths of theirs to replace anyway (e.g. ["track:Kick/drop-1"] or ["all"]), only when the person asks you
        to redo them. Without a project (SJ_DRY=1) it writes the change to a file and prints a summary."""
        ch = self.change(note)
        path = Path(out or os.environ.get("SJ_CHANGE_OUT") or Path(tempfile.gettempdir()) /
                    f"superjam-change-{os.getpid()}.json")
        path.write_text(json.dumps(ch, indent=None, separators=(",", ":")))
        if _dry() and not _project():
            return f"(test run without a project: nothing checked or saved; the change is in {path})\n" + self.summary(ch)
        a = {"file": str(path), "as": self.as_}
        if over:
            a["over"] = list(over)
        if _dry():
            a["dry"] = True
        return _call("apply_song_change", a)

    def reference(self, path):
        """A finished record to compare every later render() with, instead of pink noise: octave balance, loudness,
        punch, width and how much the loudness moves, yours against it. For a remix, the original song; otherwise
        a finished song in the style you are aiming for."""
        self._reference = str(Path(path).expanduser().resolve())
        return self

    def render(self, sections: list[str] | None = None, name: str | None = None, reference=None, **extra) -> str:
        """render_song: SuperJam renders the song (draft included) and answers with measurements per section and per
        track and a picture path. Use it to check, then change numbers and submit again. Give `name` to keep the WAV as
        renders/<name>.wav (automatic renders are pruned to the last 3); `reference` (or song.reference(...) once)
        compares the mix with a finished record; other render_song arguments (stems=True, ...) pass through."""
        if not _project():
            raise SuperJamError("render needs a project: run the script with `sj run`")
        if _dry():
            return "(test run: not rendered; the song was not changed, so there is nothing new to hear)"
        a = {"as": self.as_, **extra}
        ref = reference if reference is not None else getattr(self, "_reference", None)
        if ref:
            a["reference"] = str(Path(ref).expanduser().resolve())
        if sections:
            a["sections"] = sections
        if name:
            a["name"] = name
        return _call("render_song", a)

    def export(self, path, loudness: float | None = None) -> str:
        """Writes the song to a WAV at `path` (absolute or relative to the current folder)."""
        if not _project():
            raise SuperJamError("export needs a project: run the script with `sj run`")
        if _dry():
            return "(test run: not exported)"
        a = {"as": self.as_, "path": str(Path(path).expanduser().resolve())}
        if loudness is not None:
            a["loudness"] = loudness
        return _call("export_song_wav", a)


_TRACK_DEFAULTS = {"out": "master", "level_db": 0.0, "pan": 0.0, "mute": False, "solo": False, "sends": {}, "fx": [],
                   "duck": None}
_BUS_DEFAULTS = {"out": "master", "level_db": 0.0, "pan": 0.0, "mute": False, "fx": [], "duck": None}


def _interp(pts, t):
    for (a, va, sh), (b, vb, _) in zip(pts, pts[1:]):
        if a <= t <= b:
            if b == a or sh == "step":
                return va
            f = (t - a) / (b - a)
            if sh == "exp" and va > 0 and vb > 0:
                return va * (vb / va) ** f
            return va + (vb - va) * f
    return pts[-1][1] if t > pts[-1][0] else pts[0][1]


def _shape_at(pts, t):
    for (a, _, sh), (b, _, _) in zip(pts, pts[1:]):
        if a <= t < b:
            return sh
    return "step"


def open(whole_song: bool = False, as_: str | None = None) -> Song:
    """The project's song (SJ_SESSION), read in. `whole_song=True` says this script describes the whole song:
    tracks, buses and sections it does not name are removed when it submits. Without a project (SJ_DRY=1 or no
    SJ_SESSION) you get an empty song and submit() only writes the change to a file."""
    who = as_ or os.environ.get("SJ_AS") or "agent"
    _LIB["kits"].clear()
    _LIB["samplers"].clear()
    if not _project():
        return Song({}, whole_song, who)
    b = _sj_bin()
    r = subprocess.run([b, "call", "get_tracks", json.dumps({"as": who}), "--json"], capture_output=True, text=True)
    try:
        ans = json.loads(r.stdout)
        state = ans["data"]
    except (ValueError, KeyError, TypeError):
        raise SuperJamError(f"get_tracks did not answer with JSON: {(r.stdout + r.stderr)[:300]}")
    if not ans.get("ok", True):
        raise SuperJamError(f"get_tracks: {ans.get('text', '')}")
    # What the person (or another agent) changed since this agent last saw the song: say it where the agent reads.
    if state.get("news"):
        print(state["news"], file=sys.stderr)
    return Song(state, whole_song, who)


# ---------------------------------------------------------------- the shared sound library

def search(words: str = "", kind: str | None = None) -> str:
    """Searches the shared sound library (kits, samplers, instruments and sounds every project can play) and returns
    its answer: one line per hit with the name to use, e.g. `sound="lib:violins-long"`. kind: "kit", "sampler",
    "instrument" or "sound". Search here before making or downloading a sound."""
    args = {"words": words}
    if kind:
        args["kind"] = kind
    return _call("search_sounds", args)
