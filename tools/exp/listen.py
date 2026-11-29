#!/usr/bin/env python3
"""Stand-in ear: a listening model plus measurements, for audio nobody has heard yet.

Usage:
  python3 tools/exp/listen.py prep      # copy sessions, render stems, cut section clips, build control clips
  python3 tools/exp/listen.py measure   # measurements per song and section -> measure.json
  python3 tools/exp/listen.py ask [songs|controls|drums|bass|all]
  python3 tools/exp/listen.py report    # summary numbers -> results.json (and printed)

Work goes to ~/Library/Application Support/superjam/listen/check/. The original song sessions are never touched:
every render is made from a copy. Nothing is ever played. The model is reached through gemini_audio.py, which
reads the credential at call time and never prints or stores it.
"""
import concurrent.futures as cf
import itertools
import json
import os
import random
import re
import shutil
import subprocess
import sys
import threading

import numpy as np
import scipy.signal as sig
import soundfile as sf

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gemini_audio  # noqa: E402
from blind import lufs  # noqa: E402  (BS.1770 integrated loudness, checked against ffmpeg)

SUP = os.path.expanduser("~/Library/Application Support/superjam")
SJ = os.path.join(SUP, "bin", "sj-review")
W = os.path.join(SUP, "listen", "check")
SONGS = ["rise", "funk", "bossa"]
DRUMS = os.path.join(SUP, "testdata", "human-drums")
BASS = os.path.join(SUP, "testdata", "bass-from-guitar", "listen")
CONTROL_SECTIONS = [("rise", "chorus"), ("bossa", "chorus")]
LEAD_IN = 2.0      # seconds of the previous section kept before each section clip, to hear the join
CLIP_MAX = 30.0
SONG_REPEATS = 3
CONTROL_REPEATS = 4
BASS_REPEATS = 3
_lock = threading.Lock()


# ---------------------------------------------------------------- helpers
def sj(session, tool, **kw):
    env = {**os.environ, "SJ_SESSION": session}
    r = subprocess.run([SJ, "call", tool, json.dumps(kw)], env=env, capture_output=True, text=True, timeout=900)
    if r.returncode != 0:
        raise RuntimeError(f"sj-review {tool} failed: {r.stderr.strip()[:400]}")
    return r.stdout


def read(path):
    x, sr = sf.read(path, always_2d=True)
    return sr, x.astype(np.float64)


def write(path, sr, x):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    sf.write(path, np.clip(x, -1, 1), sr, subtype="PCM_16")


def db(v):
    return float(20 * np.log10(max(v, 1e-12)))


def sess_dir(song):
    return os.path.join(W, "sess", song)


def copy_session(song):
    dst = sess_dir(song)
    if os.path.exists(dst):
        shutil.rmtree(dst)
    shutil.copytree(os.path.join(SUP, "songs", song, "session"), dst,
                    ignore=shutil.ignore_patterns("lock", "renders", "tmp"))
    os.makedirs(os.path.join(dst, "renders"))
    os.makedirs(os.path.join(dst, "tmp"))


def song_layout(song):
    """Section ids with start and end in seconds, from get_song on the copy."""
    txt = sj(sess_dir(song), "get_song")
    order = re.search(r"Order: (.*)\n", txt).group(1)
    starts = []
    for m in re.finditer(r"(\w+) (\d+):(\d+\.\d)", order):
        starts.append((m.group(1), int(m.group(2)) * 60 + float(m.group(3))))
    durs = {m.group(1): float(m.group(2)) for m in re.finditer(r"\[(\w+)\] .*?, ([\d.]+) s\n", txt)}
    meta = json.load(open(os.path.join(sess_dir(song), "song.json")))
    secs = {s["id"]: s for s in meta["sections"]}
    out = []
    for sid, t in starts:
        out.append({"id": sid, "start": t, "end": t + durs[sid], "bars": secs[sid]["bars"],
                    "tempo": secs[sid]["tempo"], "chords": secs[sid]["chords"]})
    return {"title": meta["title"], "key": meta["key"], "style": meta["style"], "sections": out}


# ---------------------------------------------------------------- prep
def render(song, name, mute=None):
    sess = sess_dir(song)
    path = os.path.join(W, "stems", song, name + ".wav")
    if os.path.exists(path):
        return path
    if mute:
        sj(sess, "set_mix", target=mute, mute=True)
    try:
        sj(sess, "export_song_wav", path=path)
    finally:
        if mute:
            sj(sess, "set_mix", target=mute, mute=False)
    return path


def cmd_prep():
    os.makedirs(W, exist_ok=True)
    layouts = {}
    for song in SONGS:
        if not os.path.isdir(sess_dir(song)):
            copy_session(song)
        layouts[song] = song_layout(song)
        for name, mute in (("full", None), ("nobass", "bass"), ("nodrums", "drums")):
            print(song, name, render(song, name, mute), flush=True)
    json.dump(layouts, open(os.path.join(W, "layout.json"), "w"), indent=1)
    # Is the re-render the same as the delivered song.wav?
    for song in SONGS:
        sr, a = read(os.path.join(SUP, "songs", song, "out", "song.wav"))
        _, b = read(os.path.join(W, "stems", song, "full.wav"))
        n = min(len(a), len(b))
        print(song, "re-render vs song.wav: lengths", len(a), len(b), "difference",
              round(db(np.sqrt(np.mean((a[:n] - b[:n]) ** 2))) - db(np.sqrt(np.mean(a[:n] ** 2))), 1), "dB", flush=True)
    # Section clips, cut from the delivered song.wav
    clips = []
    for song in SONGS:
        sr, x = read(os.path.join(SUP, "songs", song, "out", "song.wav"))
        L = layouts[song]
        for i, s in enumerate(L["sections"]):
            lead = 0.0 if i == 0 else LEAD_IN
            t0 = s["start"] - lead
            end = len(x) / sr if i == len(L["sections"]) - 1 else s["end"]
            t1 = min(end, t0 + CLIP_MAX)
            p = os.path.join(W, "clips", song, f"{i + 1:02d}-{s['id']}.wav")
            write(p, sr, fade(sr, x[int(t0 * sr):int(t1 * sr)]))
            clips.append({"song": song, "section": s["id"], "index": i + 1, "t0": t0, "t1": t1, "lead": lead,
                          "path": p, "covers_whole": t1 >= end - 0.01})
    json.dump(clips, open(os.path.join(W, "clips.json"), "w"), indent=1)
    # Control clips with planted faults, made from the re-rendered stems (full = nobass + bass exactly)
    controls = []
    for song, section in CONTROL_SECTIONS:
        c = next(c for c in clips if c["song"] == song and c["section"] == section)
        sr, full = read(os.path.join(W, "stems", song, "full.wav"))
        _, nob = read(os.path.join(W, "stems", song, "nobass.wav"))
        _, nod = read(os.path.join(W, "stems", song, "nodrums.wav"))
        a, b = int(c["t0"] * sr), int(c["t1"] * sr)
        full, nob, nod = full[a:b], nob[a:b], nod[a:b]
        bass, drums = full - nob, full - nod
        out = {"clean": full}
        import librosa
        up = np.stack([librosa.effects.pitch_shift(bass[:, ch], sr=sr, n_steps=1) for ch in range(2)], axis=1)
        out["bass_semitone_up"] = nob + up[:len(nob)]
        d = int(0.120 * sr)
        late = np.vstack([np.zeros((d, 2)), drums[:-d]])
        out["drums_late_120ms"] = nod + late
        g = 10 ** (12 / 20)
        hard = np.clip(full * g, -0.5, 0.5)
        hard *= 10 ** ((lufs(sr, full) - lufs(sr, hard)) / 20)  # same loudness as clean
        out["hard_clipping"] = hard
        one = full.copy()
        one[:, 1] = 0.0
        out["right_channel_missing"] = one
        for kind, y in out.items():
            p = os.path.join(W, "controls", f"{song}-{section}-{kind}.wav")
            write(p, sr, fade(sr, y))
            controls.append({**c, "kind": kind, "path": p})
        # proof that the stems add back up to the mix
        print(song, section, "bass stem", round(db(np.sqrt(np.mean(bass ** 2))), 1), "dBFS rms; drums stem",
              round(db(np.sqrt(np.mean(drums ** 2))), 1), flush=True)
    json.dump(controls, open(os.path.join(W, "controls.json"), "w"), indent=1)
    print(len(clips), "section clips,", len(controls), "control clips")


def fade(sr, x, ms=15):
    n = int(sr * ms / 1000)
    x = x.copy()
    r = np.linspace(0, 1, n)[:, None]
    x[:n] *= r
    x[-n:] *= r[::-1]
    return x


# ---------------------------------------------------------------- measurements
BANDS = [(31, 63), (63, 125), (125, 250), (250, 500), (500, 1000), (1000, 2000), (2000, 4000), (4000, 8000),
         (8000, 16000)]


def band_db(sr, x):
    """Power per octave band (mono sum), in dB."""
    m = x.mean(axis=1)
    f, p = sig.welch(m, sr, nperseg=8192)
    return [10 * np.log10(max(p[(f >= lo) & (f < hi)].sum() * (f[1] - f[0]), 1e-15)) for lo, hi in BANDS]


def pink_dev(bands):
    """Each octave band's level against a pink (equal power per octave) line fitted through 63 Hz-8 kHz.
    Real mixes usually fall a bit faster than pink above 2 kHz; a band far above the line is a build-up."""
    b = np.array(bands)
    ref = b[1:8].mean()
    return [round(float(v - ref), 1) for v in b]


def width(x):
    mid, side = (x[:, 0] + x[:, 1]) / 2, (x[:, 0] - x[:, 1]) / 2
    return float(np.sqrt(np.mean(side ** 2)) / max(np.sqrt(np.mean(mid ** 2)), 1e-12))


def low_rms_db(sr, x, lo=40, hi=120):
    if len(x) == 0:
        return -120.0
    sos = sig.butter(4, [lo / (sr / 2), hi / (sr / 2)], "band", output="sos")
    return db(np.sqrt(np.mean(sig.sosfilt(sos, x.mean(axis=1)) ** 2)))


def short_term(sr, x, win=3.0, hop=1.0):
    out = []
    n, h = int(win * sr), int(hop * sr)
    for s in range(0, max(1, len(x) - n + 1), h):
        out.append((s / sr, lufs(sr, x[s:s + n])))
    return out


def gaps(sr, x, t_end, thresh_db=-50, min_s=0.3):
    """Stretches inside the music where the level stays below thresh_db (50 ms windows)."""
    h = int(0.05 * sr)
    m = np.abs(x).max(axis=1)
    lv = np.array([db(m[i:i + h].max()) for i in range(0, len(m) - h, h)])
    out, start = [], None
    for i, v in enumerate(lv):
        t = i * 0.05
        if t > t_end:
            break
        if v < thresh_db and start is None:
            start = t
        elif v >= thresh_db and start is not None:
            if t - start >= min_s:
                out.append((round(start, 2), round(t, 2)))
            start = None
    return out


def cmd_measure():
    layouts = json.load(open(os.path.join(W, "layout.json")))
    res = {}
    for song in SONGS:
        sr, x = read(os.path.join(SUP, "songs", song, "out", "song.wav"))
        _, full = read(os.path.join(W, "stems", song, "full.wav"))
        _, nob = read(os.path.join(W, "stems", song, "nobass.wav"))
        _, nod = read(os.path.join(W, "stems", song, "nodrums.wav"))
        n = min(len(full), len(nob), len(nod))
        bass, drums = full[:n] - nob[:n], full[:n] - nod[:n]
        L = layouts[song]
        music_end = L["sections"][-1]["end"]
        a = np.abs(x)
        song_res = {
            "duration_s": round(len(x) / sr, 2), "lufs": round(lufs(sr, x), 2), "peak_dbfs": round(db(a.max()), 2),
            "samples_at_or_over_0dbfs": int((a >= 0.99997).sum()), "samples_over_-0.1dbfs": int((a >= 0.9886).sum()),
            "width": round(width(x), 3), "gaps_below_-50dBFS": gaps(sr, x, music_end),
            "lr_balance_db": round(db(np.sqrt(np.mean(x[:, 0] ** 2))) - db(np.sqrt(np.mean(x[:, 1] ** 2))), 2),
            "short_term": [(round(t, 1), round(v, 1)) for t, v in short_term(sr, x)],
            "sections": [],
        }
        # biggest jumps in short-term loudness at section joins
        for s in L["sections"]:
            a0, a1 = int(s["start"] * sr), int(s["end"] * sr)
            seg = x[a0:a1]
            bseg, dseg = bass[a0:min(a1, n)], drums[a0:min(a1, n)]
            bands = band_db(sr, seg)
            # level right before and right after the join (1 s each)
            j0, j1 = x[max(0, a0 - sr):a0], x[a0:a0 + sr]
            song_res["sections"].append({
                "id": s["id"], "start": s["start"], "end": s["end"],
                "lufs": round(lufs(sr, seg), 2), "peak_dbfs": round(db(np.abs(seg).max()), 2),
                "crest_db": round(db(np.abs(seg).max()) - db(np.sqrt(np.mean(seg ** 2))), 1),
                "width": round(width(seg), 3),
                "octave_bands_vs_pink_db": dict(zip([f"{lo}" for lo, _ in BANDS], pink_dev(bands))),
                "bass_stem_lufs": round(lufs(sr, bseg), 1) if np.abs(bseg).max() > 1e-4 else None,
                "drums_stem_lufs": round(lufs(sr, dseg), 1) if np.abs(dseg).max() > 1e-4 else None,
                "low_40_120_bass_db": round(low_rms_db(sr, bseg), 1),
                "low_40_120_drums_db": round(low_rms_db(sr, dseg), 1),
                "low_40_120_mix_db": round(low_rms_db(sr, seg), 1),
                "join_jump_lu": None if a0 == 0 else round(lufs(sr, j1) - lufs(sr, j0), 1),
            })
        res[song] = song_res
        print(song, json.dumps({k: v for k, v in song_res.items() if k not in ("sections", "short_term")}), flush=True)
        for s in song_res["sections"]:
            print("  ", s["id"], s["lufs"], "pk", s["peak_dbfs"], "w", s["width"], "bass", s["bass_stem_lufs"],
                  "drums", s["drums_stem_lufs"], "low b/d/mix", s["low_40_120_bass_db"], s["low_40_120_drums_db"],
                  s["low_40_120_mix_db"], "join", s["join_jump_lu"], "bands", list(s["octave_bands_vs_pink_db"].values()))
    json.dump(res, open(os.path.join(W, "measure.json"), "w"), indent=1)


# ---------------------------------------------------------------- the listening model
CHECKS = ["clashing_notes", "out_of_time", "harsh", "muddy", "distortion", "too_loud_part", "missing_or_buried_part",
          "abrupt_join", "stereo_problem", "other"]

SONG_Q = """This is a listening test of a home-made song recording. You will hear one excerpt, {dur:.0f} seconds long, \
from a {style} song in {key} at {bpm:.0f} bpm. {where}

Listen to the whole excerpt, then answer each question honestly. Many excerpts in this test have no problems at all; \
only report a problem you actually hear, and say "no" otherwise.

Reply with only a JSON object, no other text:
{{"instruments": ["..."], "style": "a few words", "energy": 1-5,
 "checks": {{
   "clashing_notes": {{"heard": "yes" or "no", "at_s": seconds or null, "what": "short"}},
   "out_of_time": {{...same fields: a part playing out of time with the others}},
   "harsh": {{...: harsh, piercing or fizzy sound}},
   "muddy": {{...: muddy or boomy low end}},
   "distortion": {{...: clipping, crackle or unwanted distortion}},
   "too_loud_part": {{...: one part much too loud}},
   "missing_or_buried_part": {{...: a part too quiet, buried or dropping out}},
   "abrupt_join": {{...: an abrupt or awkward change between sections}},
   "stereo_problem": {{...: sound only on one side, or a broken stereo image}},
   "other": {{...}}
 }},
 "band_together": 1-5 (5 = sounds like a band playing together),
 "finished": 1-5 (5 = sounds like a finished, released record),
 "worst_thing": "one short sentence"}}"""


def where_text(c):
    if c["lead"] > 0:
        return (f"The first {c['lead']:.0f} seconds are the end of the previous section; at {c['lead']:.0f} s the "
                f"\"{c['section']}\" section begins.")
    return f"The excerpt is the \"{c['section']}\" section from the very start of the song."


def parse_json(text):
    m = re.search(r"\{.*\}", text or "", re.S)
    if not m:
        return None
    s = m.group(0)
    for cand in (s, re.sub(r",(\s*[}\]])", r"\1", s)):
        try:
            return json.loads(cand)
        except json.JSONDecodeError:
            pass
    return None


def run(path, trials, workers=6):
    done = set()
    if os.path.exists(path):
        for line in open(path):
            r = json.loads(line)
            if r.get("parsed") is not None:
                done.add(r["key"])
    todo = [t for t in trials if t["key"] not in done]
    print(f"{os.path.basename(path)}: {len(todo)} to ask ({len(done)} done)", flush=True)

    def one(t):
        try:
            reply = gemini_audio.ask(t["prompt"], t["audio"])
            parsed, err = parse_json(reply), None
        except Exception as e:
            reply, parsed, err = None, None, str(e)[:300]
        rec = {k: v for k, v in t.items() if k not in ("prompt", "audio")}
        rec.update({"reply": reply, "parsed": parsed, "error": err})
        with _lock, open(path, "a") as f:
            f.write(json.dumps(rec) + "\n")
        return rec

    n = 0
    with cf.ThreadPoolExecutor(workers) as ex:
        for rec in ex.map(one, todo):
            n += 1
            if n % 10 == 0 or rec["error"] or rec["parsed"] is None:
                print(f"  {n}/{len(todo)} {rec['key']} {'ok' if rec['parsed'] else 'FAIL'} {rec['error'] or ''}",
                      flush=True)


def song_trial(c, layouts, key, extra=None):
    L = layouts[c["song"]]
    s = next(s for s in L["sections"] if s["id"] == c["section"])
    p = SONG_Q.format(dur=c["t1"] - c["t0"], style=L["style"], key=L["key"], bpm=s["tempo"], where=where_text(c))
    return {"key": key, "song": c["song"], "section": c["section"], "prompt": p, "audio": [("Excerpt:", c["path"])],
            **(extra or {})}


def ask_songs():
    layouts = json.load(open(os.path.join(W, "layout.json")))
    clips = json.load(open(os.path.join(W, "clips.json")))
    trials = [song_trial(c, layouts, f"{c['song']}:{c['section']}:{i}") for c in clips for i in range(SONG_REPEATS)]
    random.Random("songs").shuffle(trials)
    run(os.path.join(W, "songs.jsonl"), trials)


def ask_controls():
    layouts = json.load(open(os.path.join(W, "layout.json")))
    controls = json.load(open(os.path.join(W, "controls.json")))
    trials = [song_trial(c, layouts, f"{c['song']}:{c['section']}:{c['kind']}:{i}", {"kind": c["kind"]})
              for c in controls for i in range(CONTROL_REPEATS)]
    random.Random("controls").shuffle(trials)
    run(os.path.join(W, "controls.jsonl"), trials)


PAIR_Q = """This is a listening test. You will hear two excerpts, A and B, of the same passage of a {style} song. \
They may be identical, or one of them may have a fault added to it. {named}

Listen to both completely. Reply with only a JSON object, no other text:
{{"answer": "A" or "B" or "same", "what": "one short sentence on the fault you heard"}}"""
PAIR_NAMED = {"bass_semitone_up": "Question: in which clip is the bass playing out of tune with the other instruments?",
              "drums_late_120ms": "Question: in which clip are the drums out of time with the other instruments?",
              "hard_clipping": "Question: which clip has clipping or harsh distortion?",
              "right_channel_missing": "Question: which clip has broken stereo, with one side missing?"}
PAIR_GENERIC = "Question: which clip has something wrong with it (a playing, timing, tuning or sound fault)?"


def ask_pairs():
    """Forced choice between the clean excerpt and a faulted copy, both orders, the question either naming the
    fault or not. Identical pairs (clean twice) measure invented faults."""
    layouts = json.load(open(os.path.join(W, "layout.json")))
    controls = json.load(open(os.path.join(W, "controls.json")))
    trials = []
    for song, section in CONTROL_SECTIONS:
        cs = {c["kind"]: c["path"] for c in controls if c["song"] == song and c["section"] == section}
        style = layouts[song]["style"]
        for kind in PLANTED:
            for qname, q in (("named", PAIR_NAMED[kind]), ("generic", PAIR_GENERIC)):
                for i, order in enumerate(["fault_first", "fault_second"] * 2):
                    a, b = (cs[kind], cs["clean"]) if order == "fault_first" else (cs["clean"], cs[kind])
                    trials.append({"key": f"{song}:{kind}:{qname}:{i}", "song": song, "kind": kind, "q": qname,
                                   "order": order, "expected": "A" if order == "fault_first" else "B",
                                   "prompt": PAIR_Q.format(style=style, named=q),
                                   "audio": [("Clip A:", a), ("Clip B:", b)]})
        for qname, q in (("named", PAIR_NAMED["bass_semitone_up"]), ("named", PAIR_NAMED["drums_late_120ms"]),
                         ("generic", PAIR_GENERIC), ("generic", PAIR_GENERIC)):
            n = sum(t["kind"] == "identical" and t["song"] == song for t in trials)
            trials.append({"key": f"{song}:identical:{qname}:{n}", "song": song, "kind": "identical", "q": qname,
                           "order": "same", "expected": "same", "prompt": PAIR_Q.format(style=style, named=q),
                           "audio": [("Clip A:", cs["clean"]), ("Clip B:", cs["clean"])]})
    random.Random("pairs").shuffle(trials)
    run(os.path.join(W, "pairs.jsonl"), trials)


DRUM_Q = """This is a listening test about drum feel. You will hear three clips, {names}, of the same 4 bars of drums \
on the same drum kit at the same tempo. Exactly one is a recording of a real drummer. Exactly one was programmed on \
a step sequencer: every hit exactly on the grid, with fixed loudness. The other one is the programmed version that \
software has tried to make sound human, by moving hits slightly and varying their loudness.

Listen to all three clips completely. Then reply with only a JSON object, no other text:
{{"real_drummer": "{l0}" or "{l1}" or "{l2}", "step_sequencer": "{l0}" or "{l1}" or "{l2}",
 "human_score": {{"{l0}": 1-10, "{l1}": 1-10, "{l2}": 1-10}} (10 = sounds completely like a human drummer),
 "reason": "one short sentence"}}"""


def ask_drums():
    key = {k["trio"]: k for k in json.load(open(os.path.join(DRUMS, "answers", "key.json")))}
    trials = []
    for trio in sorted(key):
        files = {L: os.path.join(DRUMS, "listen", trio, f"{L}.wav") for L in "ABC"}
        for perm in itertools.permutations("ABC"):  # all six orders; presented as clips 1, 2, 3
            labels = ["1", "2", "3"]
            p = DRUM_Q.format(names="1, 2 and 3", l0="1", l1="2", l2="3")
            audio = [(f"Clip {lab}:", files[src]) for lab, src in zip(labels, perm)]
            trials.append({"key": f"{trio}:{''.join(perm)}", "trio": trio, "perm": "".join(perm),
                           "truth": {lab: key[trio][src] for lab, src in zip(labels, perm)},
                           "style": key[trio]["style"], "prompt": p, "audio": audio})
    random.Random("drums").shuffle(trials)
    run(os.path.join(W, "drums.jsonl"), trials)


BASS_Q = """This is a listening test. You will hear one short clip that is meant to be a bass line{ctx}. Listen to the \
whole clip, then judge the low instrument.

Reply with only a JSON object, no other text:
{{"what_it_is": "real electric bass guitar" or "synth bass" or "pitched-down guitar" or "ordinary guitar" or "other",
 "real_bass_score": 1-5 (5 = certainly a real bass guitar played by a person),
 "faults": {{"wrong_notes": "yes"/"no", "octave_jumps_or_flips": "yes"/"no", "warble_or_burble": "yes"/"no",
            "late_or_soft_note_starts": "yes"/"no", "too_dark_or_muffled": "yes"/"no", "too_thin": "yes"/"no",
            "noise_or_artifacts": "yes"/"no", "robotic_timing": "yes"/"no"}},
 "worst_thing": "one short sentence"}}"""


def bass_files():
    out = []
    for f in sorted(os.listdir(BASS)):
        m = re.fullmatch(r"(.+?)-(1|2|2b|3|4|5)-([a-z0-9-]+)\.wav", f)
        if m:
            out.append({"set": m.group(1), "way": m.group(2), "name": m.group(3), "path": os.path.join(BASS, f)})
    return out


def ask_bass():
    trials = []
    for b in bass_files():
        ctx = " played together with drums" if "with-drums" in b["set"] else ""
        for i in range(BASS_REPEATS):
            trials.append({"key": f"{b['set']}:{b['way']}:{i}", **{k: b[k] for k in ("set", "way", "name")},
                           "prompt": BASS_Q.format(ctx=ctx), "audio": [("Clip:", b["path"])]})
    random.Random("bass").shuffle(trials)
    run(os.path.join(W, "bass.jsonl"), trials)


# ---------------------------------------------------------------- report
def load(name):
    p = os.path.join(W, name)
    if not os.path.exists(p):
        return []
    best = {}
    for line in open(p):
        r = json.loads(line)
        if r.get("parsed") is not None or r["key"] not in best:
            best[r["key"]] = r
    return [r for r in best.values() if r.get("parsed")]


def heard(r, check):
    c = (r["parsed"].get("checks") or {}).get(check) or {}
    return str(c.get("heard", "")).lower().startswith("y")


def num(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def mean(xs):
    xs = [x for x in xs if x is not None]
    return round(float(np.mean(xs)), 2) if xs else None


PLANTED = {"bass_semitone_up": ["clashing_notes"], "drums_late_120ms": ["out_of_time"],
           "hard_clipping": ["distortion", "harsh"], "right_channel_missing": ["stereo_problem"]}


def cmd_report():
    res = {}
    ctl = load("controls.jsonl")
    rows = {}
    for kind in ["clean"] + list(PLANTED):
        rs = [r for r in ctl if r["kind"] == kind]
        rows[kind] = {"n": len(rs), **{c: sum(heard(r, c) for r in rs) for c in CHECKS},
                      "band": mean([num(r["parsed"].get("band_together")) for r in rs]),
                      "finished": mean([num(r["parsed"].get("finished")) for r in rs])}
    res["controls"] = rows
    pr = load("pairs.jsonl")
    pt = {}
    for r in pr:
        ans = str(r["parsed"].get("answer", "")).strip().upper()
        ans = {"A": "A", "B": "B", "SAME": "same"}.get(ans)
        t = pt.setdefault(f"{r['kind']}/{r['q']}", {"n": 0, "right": 0, "wrong": 0, "same": 0, "picked_B": 0})
        t["n"] += 1
        t["right"] += ans == r["expected"]
        t["wrong"] += ans in ("A", "B") and ans != r["expected"]
        t["same"] += ans == "same"
        t["picked_B"] += ans == "B"
    res["pairs"] = dict(sorted(pt.items()))
    # clean section clips of the two control sections also count as clean repeats
    songs = load("songs.jsonl")
    clean_extra = [r for r in songs if (r["song"], r["section"]) in CONTROL_SECTIONS]
    res["controls_clean_from_song_run"] = {"n": len(clean_extra),
                                           **{c: sum(heard(r, c) for r in clean_extra) for c in CHECKS}}
    # false alarm base rate over every song clip, per check (the songs are not known to be clean)
    res["song_check_rates"] = {c: round(sum(heard(r, c) for r in songs) / max(len(songs), 1), 2) for c in CHECKS}
    per = {}
    for r in songs:
        per.setdefault((r["song"], r["section"]), []).append(r)
    sec = []
    clips = json.load(open(os.path.join(W, "clips.json")))
    for c in clips:
        rs = per.get((c["song"], c["section"]), [])
        sec.append({"song": c["song"], "section": c["section"], "t0": c["t0"], "n": len(rs),
                    "checks": {k: sum(heard(r, k) for r in rs) for k in CHECKS},
                    "at": {k: [(r["parsed"]["checks"][k].get("at_s"), r["parsed"]["checks"][k].get("what"))
                               for r in rs if heard(r, k)] for k in CHECKS},
                    "band": mean([num(r["parsed"].get("band_together")) for r in rs]),
                    "finished": mean([num(r["parsed"].get("finished")) for r in rs]),
                    "energy": mean([num(r["parsed"].get("energy")) for r in rs]),
                    "instruments": [r["parsed"].get("instruments") for r in rs],
                    "style": [r["parsed"].get("style") for r in rs],
                    "worst": [r["parsed"].get("worst_thing") for r in rs]})
    res["sections"] = sec
    # drums
    dr = load("drums.jsonl")
    d = {"n": len(dr), "real_right": 0, "flat_right": 0, "hum_called_real": 0, "flat_called_real": 0,
         "hum_nearer_real": 0, "hum_above_flat": 0, "flat_above_hum": 0, "scored": 0, "pos_real": {"1": 0, "2": 0, "3": 0},
         "mean_score": {"original": [], "humanized": [], "flat": []}, "per_trio": {}}
    for r in dr:
        p, t = r["parsed"], r["truth"]
        inv = {v: k for k, v in t.items()}
        rd, sq = str(p.get("real_drummer")), str(p.get("step_sequencer"))
        d["pos_real"][rd] = d["pos_real"].get(rd, 0) + 1
        pt = d["per_trio"].setdefault(r["trio"], {"n": 0, "real_right": 0, "flat_right": 0, "hum_above_flat": 0})
        pt["n"] += 1
        if t.get(rd) == "original":
            d["real_right"] += 1
            pt["real_right"] += 1
        if t.get(rd) == "humanized":
            d["hum_called_real"] += 1
        if t.get(rd) == "flat":
            d["flat_called_real"] += 1
        if t.get(sq) == "flat":
            d["flat_right"] += 1
            pt["flat_right"] += 1
        sc = p.get("human_score") or {}
        s = {kind: num(sc.get(inv[kind])) for kind in ("original", "humanized", "flat")}
        if None not in s.values():
            d["scored"] += 1
            for k, v in s.items():
                d["mean_score"][k].append(v)
            if abs(s["humanized"] - s["original"]) < abs(s["flat"] - s["original"]):
                d["hum_nearer_real"] += 1
            if s["humanized"] > s["flat"]:
                d["hum_above_flat"] += 1
                pt["hum_above_flat"] += 1
            elif s["flat"] > s["humanized"]:
                d["flat_above_hum"] += 1
    d["mean_score"] = {k: mean(v) for k, v in d["mean_score"].items()}
    res["drums"] = d
    # bass
    ba = load("bass.jsonl")
    ways = {}
    for r in ba:
        w = ways.setdefault(r["way"], {"n": 0, "called_real_bass": 0, "score": [], "faults": {}, "what": {}})
        p = r["parsed"]
        w["n"] += 1
        what = str(p.get("what_it_is", "")).lower()
        w["what"][what] = w["what"].get(what, 0) + 1
        if "real" in what and "bass" in what:
            w["called_real_bass"] += 1
        w["score"].append(num(p.get("real_bass_score")))
        for f, v in (p.get("faults") or {}).items():
            if str(v).lower().startswith("y"):
                w["faults"][f] = w["faults"].get(f, 0) + 1
    for w in ways.values():
        w["score"] = mean(w["score"])
    res["bass_by_way"] = dict(sorted(ways.items()))
    bset = {}
    for r in ba:
        bset.setdefault(r["set"], {}).setdefault(r["way"], []).append(num(r["parsed"].get("real_bass_score")))
    res["bass_by_set"] = {s: {w: mean(v) for w, v in sorted(ws.items())} for s, ws in sorted(bset.items())}
    json.dump(res, open(os.path.join(W, "results.json"), "w"), indent=1)
    print(json.dumps({k: v for k, v in res.items() if k != "sections"}, indent=1))
    for s in sec:
        hits = {k: v for k, v in s["checks"].items() if v}
        print(s["song"], s["section"], "n", s["n"], "band", s["band"], "fin", s["finished"], "energy", s["energy"], hits)


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "prep":
        cmd_prep()
    elif cmd == "measure":
        cmd_measure()
    elif cmd == "ask":
        what = sys.argv[2] if len(sys.argv) > 2 else "all"
        for name, fn in (("controls", ask_controls), ("pairs", ask_pairs), ("songs", ask_songs), ("drums", ask_drums),
                         ("bass", ask_bass)):
            if what in (name, "all"):
                fn()
    elif cmd == "report":
        cmd_report()
    else:
        sys.exit(__doc__)
