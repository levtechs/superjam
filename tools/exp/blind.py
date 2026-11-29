#!/usr/bin/env python3
"""Blind direction test (experiment 2).

For every installed block of a run: export its target at slider 0, +1 (and -1 when bipolar), match loudness,
then ask a listening model which of two unlabeled clips is more <adjective>, several times with the order
shuffled. Catch trials measure the judge. A second judge reads the measurements picked in advance below.

Usage:
  python3 tools/exp/blind.py export  <run>        # copy sessions, render clips, measure
  python3 tools/exp/blind.py judge   <run> [--votes 6]
  python3 tools/exp/blind.py catch   <run>        # identical-clip and obvious-difference trials
  python3 tools/exp/blind.py report  <run>        # writes results.json in the work folder
  python3 tools/exp/blind.py sheet   <run>        # owner's listening sheet (clips + separate answer key)

Work goes to ~/Library/Application Support/superjam/blind-work/<run>/. Original sessions are never touched.
Nothing is ever played.
"""
import concurrent.futures as cf
import json
import os
import random
import re
import shutil
import subprocess
import sys
import threading

import numpy as np
import scipy.io.wavfile as wavfile
import scipy.signal as sig

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gemini_audio  # noqa: E402

SUP = os.path.expanduser("~/Library/Application Support/superjam")
SJ = os.path.join(SUP, "bin", "sj-exp")
EXP = os.path.join(SUP, "experiments")
WORK = os.path.join(SUP, "blind-work")
LISTEN = os.path.join(SUP, "listen", "blind")
PROMPTS = json.load(open(os.path.join(HERE, "prompts.json")))
PROMPT_BY_ID = {p["id"]: p for p in PROMPTS}
TARGET_LUFS = -20.0
PEAK_CEILING = -1.0

# Judge 2, chosen before any result was looked at, from `sj-exp guide` "Words to signal".
# metric, direction when the slider goes up, smallest change that counts, confidence in the pick.
MEASURE_PICK = {
    "p01": ("punch_db", +1, 1.0, "high"),          # punchy: first 5-30 ms up
    "p02": ("bass_db", +1, 1.0, "high"),           # heavy: 60-120 Hz up
    "p03": ("band_presence_db", +1, 1.0, "high"),  # crack: 3-6 kHz
    "p04": ("crest_db", -1, 1.0, "high"),          # fat: crest falls
    "p05": ("bass_db", +1, 1.0, "low"),            # juicy: low bump (no formal definition)
    "p06": ("sustain_ms", +1, 0.15, "high"),       # big room: sustain up
    "p07": ("band_presence_db", -1, 1.0, "high"),  # smoother, less harsh: presence down
    "p08": ("band_air_db", +1, 1.0, "high"),       # shimmer: air up
    "p09": ("band_air_db", -1, 1.0, "medium"),     # lo-fi: band-limited top
    "p10": ("sustain_ms", -1, 0.15, "high"),       # tight, dry: sustain down
    "p11": ("harmonics_db", +1, 3.0, "high"),      # crunch: harmonics up
    "p12": ("tilt_db_oct", -1, 0.3, "high"),       # warm: tilt down
    "p13": ("width", +1, 0.05, "high"),            # wide: width up
    "p14": ("centroid_hz", +1, 0.05, "low"),       # wah: vowel sweep, brightness follows playing
    "p15": ("range_db", +1, 1.5, "medium"),        # tremolo: level swings
    "p16": ("harmonics_db", +1, 3.0, "high"),      # fuzz: harmonics up
    "p17": ("sustain_ms", +1, 0.15, "medium"),     # dreamy: reverb tail
    "p18": ("tilt_db_oct", -1, 0.3, "medium"),     # underwater: top rolled off
    "p19": ("harmonics_db", +1, 3.0, "high"),      # gritty: harmonics up
    "p20": ("crest_db", -1, 1.0, "medium"),        # glue: gentle compression
    "p21": ("sustain_ms", +1, 0.15, "medium"),     # gated reverb: a tail, cut short
    "p22": ("band_presence_db", +1, 1.0, "high"),  # click: 3-6 kHz
    "p23": ("range_db", +1, 1.5, "low"),           # pump: audible level swings
    "p24": ("tilt_db_oct", +1, 0.3, "low"),        # glassy: bright clean top
}
RELATIVE = {"sustain_ms", "centroid_hz"}  # thresholds for these are fractions of the before value

TARGET_DESC = {
    "kick": "a kick drum on its own",
    "snare": "a snare drum on its own",
    "hats": "hi-hats on their own",
    "toms": "tom drums on their own",
    "overheads": "the overhead cymbal microphones of a drum kit",
    "room": "the room microphones of a drum kit",
    "drums": "a full drum kit",
    "guitar": "an electric guitar riff",
    "keys": "electric piano chords",
    "master": "a full band mix (drums, guitar, electric piano)",
}

_lock = threading.Lock()


# ---------------------------------------------------------------- audio helpers
def read_wav(path):
    sr, x = wavfile.read(path)
    if x.dtype == np.int16:
        x = x / 32768.0
    elif x.dtype == np.int32:
        x = x / 2147483648.0
    x = np.asarray(x, dtype=np.float64)
    if x.ndim == 1:
        x = x[:, None]
    return sr, x


def write_wav(path, sr, x):
    x = np.clip(x, -1, 1)
    wavfile.write(path, sr, (x * 32767).round().astype(np.int16))


def lufs(sr, x):
    """ITU-R BS.1770-4 integrated loudness (K-weighting, 400 ms blocks, -70 and -10 LU gates)."""
    # K-weighting designed for the actual rate (bilinear of the analogue prototype, as pyloudnorm does).
    f0, g, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = np.tan(np.pi * f0 / sr)
    vh, vb = 10 ** (g / 20), (10 ** (g / 20)) ** 0.4996667741545416
    a0 = 1 + k / q + k * k
    b1 = [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0]
    a1 = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    f0, q = 38.13547087602444, 0.5003270373238773
    k = np.tan(np.pi * f0 / sr)
    a0 = 1 + k / q + k * k
    b2 = [1, -2, 1]
    a2 = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    y = sig.lfilter(b2, a2, sig.lfilter(b1, a1, x, axis=0), axis=0)
    n, hop = int(0.4 * sr), int(0.1 * sr)
    if len(y) < n:
        return -70.0
    starts = range(0, len(y) - n + 1, hop)
    z = np.array([np.mean(y[s:s + n] ** 2, axis=0).sum() for s in starts])
    lk = -0.691 + 10 * np.log10(np.maximum(z, 1e-12))
    z = z[lk > -70]
    if len(z) == 0:
        return -70.0
    rel = -0.691 + 10 * np.log10(z.mean()) - 10
    z = z[(-0.691 + 10 * np.log10(z)) > rel]
    return float(-0.691 + 10 * np.log10(z.mean()))


def peak_db(x):
    return float(20 * np.log10(max(np.abs(x).max(), 1e-9)))


def fade(sr, x, ms=10):
    n = int(sr * ms / 1000)
    r = np.linspace(0, 1, n)[:, None]
    x = x.copy()
    x[:n] *= r
    x[-n:] *= r[::-1]
    return x


def normalise_group(sr, clips):
    """Bring every clip of one block to the same loudness: TARGET_LUFS, lowered for all if a peak would pass
    PEAK_CEILING. Returns the clips and the common level."""
    louds = [lufs(sr, c) for c in clips]
    level = TARGET_LUFS
    for c, l in zip(clips, louds):
        level = min(level, PEAK_CEILING - (peak_db(c) - l))
    out = list(clips)
    # The -70 LUFS absolute gate depends on level, so quiet solo clips need a few passes to land exactly.
    for _ in range(4):
        out = [c * 10 ** ((level - lufs(sr, c)) / 20) for c in out]
    peak = max(peak_db(c) for c in out)
    if peak > PEAK_CEILING:
        out = [c * 10 ** ((PEAK_CEILING - peak) / 20) for c in out]
        level += PEAK_CEILING - peak
    return out, louds, level


# ---------------------------------------------------------------- sj-exp
def sj(session, *args):
    env = {**os.environ, "SJ_SESSION": session}
    r = subprocess.run([SJ, *args], env=env, capture_output=True, text=True, timeout=600)
    if r.returncode != 0:
        raise RuntimeError(f"sj-exp {' '.join(args[:2])} failed: {r.stderr.strip()[:400]}")
    return r.stdout


def call(session, tool, **kw):
    return sj(session, "call", tool, json.dumps(kw))


def parse_measure(text):
    m = {}
    for line in text.splitlines():
        p = line.split()
        if len(p) == 4 and re.fullmatch(r"[a-z_]+", p[0]):
            try:
                m[p[0]] = {"before": float(p[1]), "after": float(p[2])}
            except ValueError:
                pass
    d = re.search(r"Difference signal: (-?[\d.]+) dB", text)
    lc = re.search(r"Loudness change: ([+-]?[\d.]+) dB", text)
    return {"metrics": m, "diff_db": float(d.group(1)) if d else None,
            "loudness_change_db": float(lc.group(1)) if lc else None}


def block_info(session):
    st = json.load(open(os.path.join(session, "state.json")))
    for target, chain in st["chains"].items():
        for b in chain:
            man = json.load(open(os.path.join(session, "blocks", b["block"], f"v{b['version']}", "manifest.json")))
            return {"block": b["block"], "version": b["version"], "chain_target": target,
                    "bipolar": bool(man.get("slider", {}).get("bipolar")),
                    "neg_label": man.get("slider", {}).get("neg_label"),
                    "pos_label": man.get("slider", {}).get("pos_label"),
                    "intent": man.get("intent"), "name": man.get("name")}
    return None


# ---------------------------------------------------------------- export
def export_one(run, rid):
    wd = os.path.join(WORK, run, rid)
    done = os.path.join(wd, "export.json")
    if os.path.exists(done):
        return json.load(open(done))
    src = os.path.join(EXP, run, rid, "session")
    sess = os.path.join(wd, "session")
    if os.path.exists(sess):
        shutil.rmtree(sess)
    os.makedirs(wd, exist_ok=True)
    shutil.copytree(src, sess, ignore=shutil.ignore_patterns("lock", "renders", "tmp"))
    os.makedirs(os.path.join(sess, "renders"), exist_ok=True)
    os.makedirs(os.path.join(sess, "tmp"), exist_ok=True)
    info = block_info(sess)
    if info is None:
        rec = {"id": rid, "installed": False}
        json.dump(rec, open(done, "w"), indent=1)
        return rec
    target = info["chain_target"]
    positions = [0.0, 1.0] + ([-1.0] if info["bipolar"] else [])
    raw = {}
    for v in positions:
        call(sess, "set_slider", block=info["block"], value=v)
        out = call(sess, "export_wav", name={0.0: "zero", 1.0: "pos", -1.0: "neg"}[v], target=target)
        path = re.search(r"to (/.*\.wav)", out).group(1).strip()
        raw[v] = path
    call(sess, "set_slider", block=info["block"], value=0.0)
    sr = None
    clips = []
    for v in positions:
        sr, x = read_wav(raw[v])
        clips.append(x)
    exported_lufs = {f"{v:+.0f}": round(lufs(sr, c), 2) for v, c in zip(positions, clips)}
    normed, louds, level = normalise_group(sr, clips)
    clip_paths, final_lufs, final_peak = {}, {}, {}
    os.makedirs(os.path.join(wd, "clips"), exist_ok=True)
    for v, c in zip(positions, normed):
        c = fade(sr, c)
        p = os.path.join(wd, "clips", f"s{v:+.0f}.wav")
        write_wav(p, sr, c)
        _, back = read_wav(p)
        clip_paths[f"{v:+.0f}"] = p
        final_lufs[f"{v:+.0f}"] = round(lufs(sr, back), 2)
        final_peak[f"{v:+.0f}"] = round(peak_db(back), 2)
    meas = {}
    for v in positions:
        if v == 0:
            continue
        meas[f"{v:+.0f}"] = parse_measure(call(sess, "render_and_measure", block=info["block"], slider=v,
                                               target=target, picture=False))
    rec = {"id": rid, "installed": True, **info, "target": target, "positions": positions,
           "exported_lufs": exported_lufs, "clip_lufs": final_lufs, "clip_peak_db": final_peak,
           "common_level": round(level, 2), "clips": clip_paths, "measure": meas, "sr": sr}
    json.dump(rec, open(done, "w"), indent=1)
    return rec


def cmd_export(run):
    ids = [p["id"] for p in PROMPTS if os.path.isdir(os.path.join(EXP, run, p["id"], "session"))]
    recs = []
    with cf.ThreadPoolExecutor(6) as ex:
        for rec in ex.map(lambda r: export_one(run, r), ids):
            recs.append(rec)
            if rec.get("installed"):
                print(rec["id"], rec["block"], "bipolar" if rec["bipolar"] else "unipolar",
                      "exported LUFS", rec["exported_lufs"], "clip LUFS", rec["clip_lufs"], flush=True)
            else:
                print(rec["id"], "no installed block", flush=True)
    return recs


# ---------------------------------------------------------------- judge 1
QUESTION = """This is a listening test. You will hear two audio clips, A and B. Both are the same short passage of \
{desc}, played at matched loudness; they differ at most in how the sound has been processed, and the difference \
may be small or absent.

Question: which clip sounds {adjective}?

Listen to both clips completely before answering. If you cannot hear any difference between them, answer "same". \
Reply with only a JSON object, no other text:
{{"answer": "A" or "B" or "same", "difference": "none" or "slight" or "clear", "reason": "one short sentence"}}"""


def parse_answer(text):
    m = re.search(r"\{.*\}", text, re.S)
    if m:
        try:
            j = json.loads(m.group(0))
            a = str(j.get("answer", "")).strip().strip('"').upper()
            a = {"A": "A", "B": "B", "SAME": "same"}.get(a)
            if a:
                return a, j.get("difference"), j.get("reason")
        except json.JSONDecodeError:
            pass
    t = text.strip().upper()
    for k in ("SAME", "A", "B"):
        if re.search(rf'"?ANSWER"?\s*:\s*"?{k}\b', t):
            return ("same" if k == "SAME" else k), None, text[:200]
    return None, None, text[:200]


def ask_pair(desc, adjective, clip_a, clip_b):
    q = QUESTION.format(desc=desc, adjective=adjective)
    reply = gemini_audio.ask(q, [("Clip A:", clip_a), ("Clip B:", clip_b)])
    return parse_answer(reply)


def run_trials(path, trials, workers=6):
    """trials: dicts with key, desc, adjective, a, b, and the expected answer. Results append to path."""
    done = set()
    if os.path.exists(path):
        for line in open(path):
            done.add(json.loads(line)["key"])
    todo = [t for t in trials if t["key"] not in done]
    print(f"{len(todo)} trials to run ({len(done)} already done)", flush=True)

    def one(t):
        try:
            ans, diff, reason = ask_pair(t["desc"], t["adjective"], t["a"], t["b"])
            err = None
        except Exception as e:
            ans, diff, reason, err = None, None, None, str(e)[:300]
        rec = {**{k: v for k, v in t.items() if k not in ("a", "b")}, "answer": ans, "difference": diff,
               "reason": reason, "error": err}
        with _lock:
            with open(path, "a") as f:
                f.write(json.dumps(rec) + "\n")
        return rec

    n = 0
    with cf.ThreadPoolExecutor(workers) as ex:
        for rec in ex.map(one, todo):
            n += 1
            if n % 20 == 0 or rec["error"]:
                print(f"  {n}/{len(todo)} {rec['key']} -> {rec['answer']} {rec['error'] or ''}", flush=True)


def load_exports(run):
    recs = []
    for p in PROMPTS:
        f = os.path.join(WORK, run, p["id"], "export.json")
        if os.path.exists(f):
            r = json.load(open(f))
            if r.get("installed"):
                r["_run"] = run
                recs.append(r)
    return recs


def pairs_for(rec):
    """(name, more-adjective clip, less-adjective clip). +1 should be more than 0; 0 more than -1."""
    out = [("up", rec["clips"]["+1"], rec["clips"]["+0"])]
    if rec["bipolar"]:
        out.append(("down", rec["clips"]["+0"], rec["clips"]["-1"]))
    return out


def cmd_judge(run, votes=6):
    rng = random.Random(f"blind-{run}")
    trials = []
    for rec in load_exports(run):
        p = PROMPT_BY_ID[rec["id"]]
        for name, more, less in pairs_for(rec):
            orders = ["more_first", "less_first"] * (votes // 2)
            rng.shuffle(orders)
            for i, o in enumerate(orders):
                a, b = (more, less) if o == "more_first" else (less, more)
                trials.append({"key": f"{rec['id']}:{name}:{i}", "id": rec["id"], "pair": name, "order": o,
                               "expected": "A" if o == "more_first" else "B", "desc": TARGET_DESC[rec["target"]],
                               "adjective": p["adjective"], "a": a, "b": b})
    rng.shuffle(trials)
    run_trials(os.path.join(WORK, run, "votes.jsonl"), trials)


# ---------------------------------------------------------------- catch trials
def make_obvious(src, dst_dir):
    sr, x = read_wav(src)
    out = {}
    # darker: low-pass at 700 Hz
    b, a = sig.butter(4, 700 / (sr / 2), "low")
    out["darker"] = sig.lfilter(b, a, x, axis=0)
    # more distorted: drive 24 dB into tanh
    g = 10 ** (24 / 20) / max(np.abs(x).max(), 1e-9) * 0.25
    out["more distorted"] = np.tanh(x * g)
    # more reverberant: 2 s decaying noise tail, 50 % wet
    rng = np.random.default_rng(7)
    n = int(2.0 * sr)
    ir = rng.standard_normal((n, x.shape[1])) * np.exp(-np.arange(n) / (0.35 * sr))[:, None]
    wet = np.stack([sig.fftconvolve(x[:, c], ir[:, c])[: len(x)] for c in range(x.shape[1])], axis=1)
    wet *= np.sqrt(np.mean(x ** 2) / max(np.mean(wet ** 2), 1e-12))
    out["more reverberant"] = 0.6 * x + 0.6 * wet
    paths = {}
    os.makedirs(dst_dir, exist_ok=True)
    for name, y in out.items():
        (yy, xx), _, _ = normalise_group(sr, [y, x])
        p = os.path.join(dst_dir, name.replace(" ", "_") + ".wav")
        write_wav(p, sr, fade(sr, yy))
        paths[name] = p
    ref = os.path.join(dst_dir, "ref.wav")
    (_, xx), _, _ = normalise_group(sr, [out["darker"], x])
    write_wav(ref, sr, fade(sr, xx))
    return ref, paths


def cmd_catch(run):
    rng = random.Random(f"catch-{run}")
    trials = []
    recs = load_exports(run)
    for rec in recs:  # identical clip twice, once with each pair's adjective
        p = PROMPT_BY_ID[rec["id"]]
        for i in range(2):
            c = rec["clips"]["+0"]
            trials.append({"key": f"same:{rec['id']}:{i}", "kind": "identical", "id": rec["id"], "expected": "same",
                           "desc": TARGET_DESC[rec["target"]], "adjective": p["adjective"], "a": c, "b": c})
    seen = {}
    for rec in recs:  # one source clip per target type
        seen.setdefault(rec["target"], rec)
    for target, rec in seen.items():
        ref, obvious = make_obvious(rec["clips"]["+0"], os.path.join(WORK, run, "catch", target))
        for adj, path in obvious.items():
            for i, o in enumerate(["more_first", "less_first"]):
                a, b = (path, ref) if o == "more_first" else (ref, path)
                trials.append({"key": f"obvious:{target}:{adj}:{i}", "kind": "obvious", "target": target,
                               "transform": adj, "order": o, "expected": "A" if o == "more_first" else "B",
                               "desc": TARGET_DESC[target], "adjective": adj, "a": a, "b": b})
    rng.shuffle(trials)
    run_trials(os.path.join(WORK, run, "catch.jsonl"), trials)


# ---------------------------------------------------------------- judge 2 and report
def probe_harmonics(rec, v):
    """harmonics_db is not in render_and_measure's table: take the loudest 'Harmonics added to clean tones'
    figure from probe_block. At slider 0 the host bypasses the block, so the tone is clean."""
    sess = os.path.join(WORK, rec["_run"], rec["id"], "session")
    out = call(sess, "probe_block", block=rec["block"], slider=v)
    line = next((l for l in out.splitlines() if l.startswith("Harmonics added")), "")
    vals = [float(x) for x in re.findall(r"dB: (-?[\d.]+) dB", line)]
    return max(vals) if vals else None


def judge2(rec):
    metric, sign, thresh, conf = MEASURE_PICK[rec["id"]]
    out = {}
    for pos, m in rec["measure"].items():
        mm = m["metrics"].get(metric)
        if metric == "harmonics_db":
            h0 = probe_harmonics(rec, 0.0)
            h1 = probe_harmonics(rec, float(pos))
            mm = None if h0 is None or h1 is None else {"before": h0, "after": h1}
        if mm is None:
            out[pos] = {"metric": metric, "verdict": "not measured"}
            continue
        delta = mm["after"] - mm["before"]
        want = sign * (1 if pos == "+1" else -1)
        size = abs(delta) / max(abs(mm["before"]), 1e-9) if metric in RELATIVE else abs(delta)
        if size < thresh:
            verdict = "too small"
        else:
            verdict = "right" if np.sign(delta) == want else "wrong"
        out[pos] = {"metric": metric, "before": mm["before"], "after": mm["after"], "delta": round(delta, 3),
                    "verdict": verdict, "confidence": conf, "diff_db": m["diff_db"]}
    return out


def tally(votes):
    right = sum(v["answer"] == v["expected"] for v in votes)
    wrong = sum(v["answer"] in ("A", "B") and v["answer"] != v["expected"] for v in votes)
    same = sum(v["answer"] == "same" for v in votes)
    bad = sum(v["answer"] is None for v in votes)
    return {"n": len(votes), "right": right, "wrong": wrong, "same": same, "unparsed_or_error": bad}


def cmd_report(run):
    recs = load_exports(run)
    vpath = os.path.join(WORK, run, "votes.jsonl")
    votes = [json.loads(l) for l in open(vpath)] if os.path.exists(vpath) else []
    cpath = os.path.join(WORK, run, "catch.jsonl")
    catch = [json.loads(l) for l in open(cpath)] if os.path.exists(cpath) else []
    rows = []
    all_votes = []
    for rec in recs:
        for name, _, _ in pairs_for(rec):
            vs = [v for v in votes if v["id"] == rec["id"] and v["pair"] == name and v["answer"] is not None]
            all_votes += vs
            t = tally(vs)
            if t["n"] == 0:
                majority = "no votes"
            elif t["right"] * 2 > t["n"]:
                majority = "right"
            elif t["wrong"] * 2 > t["n"]:
                majority = "wrong"
            elif t["same"] * 2 > t["n"]:
                majority = "no difference"
            else:
                majority = "split"
            j2 = judge2(rec)["+1" if name == "up" else "-1"]
            # Order bias inside this pair: did the judge just pick A (or B) every time?
            picks = [v["answer"] for v in vs if v["answer"] in ("A", "B")]
            rows.append({"id": rec["id"], "block": rec["block"], "target": rec["target"], "pair": name,
                         "adjective": PROMPT_BY_ID[rec["id"]]["adjective"], "votes": t, "majority": majority,
                         "picks_A": picks.count("A"), "picks_B": picks.count("B"),
                         "judge2": j2, "clip_lufs": rec["clip_lufs"], "exported_lufs": rec["exported_lufs"]})
    c_ident = [c for c in catch if c.get("kind") == "identical" and c["answer"] is not None]
    c_obv = [c for c in catch if c.get("kind") == "obvious" and c["answer"] is not None]
    by_transform = {}
    for c in c_obv:
        by_transform.setdefault(c["transform"], []).append(c)
    allA = sum(v["answer"] == "A" for v in all_votes)
    allB = sum(v["answer"] == "B" for v in all_votes)
    summary = {
        "run": run,
        "blocks": len(recs),
        "pairs": len(rows),
        "pairs_majority_right": sum(r["majority"] == "right" for r in rows),
        "pairs_majority_wrong": sum(r["majority"] == "wrong" for r in rows),
        "pairs_majority_no_difference": sum(r["majority"] == "no difference" for r in rows),
        "pairs_split": sum(r["majority"] == "split" for r in rows),
        "votes": tally(all_votes),
        "vote_picks": {"A": allA, "B": allB},
        "errors": sum(v["answer"] is None for v in votes),
        "catch_identical": tally(c_ident),
        "catch_obvious": tally(c_obv),
        "catch_obvious_by_transform": {k: tally(v) for k, v in by_transform.items()},
        "judge2": {
            "pairs": len(rows),
            "right": sum(r["judge2"].get("verdict") == "right" for r in rows),
            "wrong": sum(r["judge2"].get("verdict") == "wrong" for r in rows),
            "too_small": sum(r["judge2"].get("verdict") == "too small" for r in rows),
            "not_measured": sum(r["judge2"].get("verdict") == "not measured" for r in rows),
        },
        "rows": rows,
    }
    json.dump(summary, open(os.path.join(WORK, run, "results.json"), "w"), indent=1)
    s = {k: v for k, v in summary.items() if k != "rows"}
    print(json.dumps(s, indent=1))
    for r in rows:
        t = r["votes"]
        print(f"{r['id']} {r['block']:<20} {r['pair']:<4} {r['majority']:<13} right {t['right']}/{t['n']} "
              f"wrong {t['wrong']} same {t['same']}  A/B {r['picks_A']}/{r['picks_B']}  "
              f"j2 {r['judge2'].get('metric')} {r['judge2'].get('delta')} {r['judge2'].get('verdict')} "
              f"diff {r['judge2'].get('diff_db')}")
    return summary


# ---------------------------------------------------------------- owner's sheet
def cmd_sheet(run):
    rng = random.Random("owner-sheet")
    recs = load_exports(run)
    items = []
    for rec in recs:
        for name, more, less in pairs_for(rec):
            items.append((rec, name, more, less))
    rng.shuffle(items)
    if os.path.isdir(LISTEN):
        for f in os.listdir(LISTEN):
            if re.fullmatch(r"\d\d_[AB]\.wav", f) or f in ("answer-key.json", "answer-key.md", "questions.md"):
                os.remove(os.path.join(LISTEN, f))
    os.makedirs(LISTEN, exist_ok=True)
    key, questions = [], []
    for n, (rec, name, more, less) in enumerate(items, 1):
        p = PROMPT_BY_ID[rec["id"]]
        more_is_a = rng.random() < 0.5
        a, b = (more, less) if more_is_a else (less, more)
        shutil.copyfile(a, os.path.join(LISTEN, f"{n:02d}_A.wav"))
        shutil.copyfile(b, os.path.join(LISTEN, f"{n:02d}_B.wav"))
        questions.append((n, TARGET_DESC[rec["target"]], p["adjective"]))
        key.append({"n": n, "answer": "A" if more_is_a else "B", "id": rec["id"], "block": rec["block"],
                    "pair": name, "words": p["words"],
                    "clips": {"A": "slider " + (("+100%" if name == "up" else "0") if more_is_a else
                                                ("0" if name == "up" else "-100%")),
                              "B": "slider " + (("0" if name == "up" else "-100%") if more_is_a else
                                                ("+100%" if name == "up" else "0"))}})
    json.dump(key, open(os.path.join(LISTEN, "answer-key.json"), "w"), indent=1)
    with open(os.path.join(LISTEN, "answer-key.md"), "w") as f:
        f.write("# Answer key (open after you have answered)\n\n| # | more | prompt | block | pair | A | B |\n"
                "|---|---|---|---|---|---|---|\n")
        for k in key:
            f.write(f"| {k['n']:02d} | {k['answer']} | {k['words']} | {k['block']} | {k['pair']} | "
                    f"{k['clips']['A']} | {k['clips']['B']} |\n")
    with open(os.path.join(LISTEN, "questions.md"), "w") as f:
        f.write("# Questions\n\nFor each number play NN_A.wav then NN_B.wav. Write A, B or = (no difference).\n\n"
                "| # | what you hear | which is ... | your answer |\n|---|---|---|---|\n")
        for n, desc, adj in questions:
            f.write(f"| {n:02d} | {desc} | {adj} | |\n")
    print(f"{len(items)} pairs written to {LISTEN}")
    return questions


if __name__ == "__main__":
    cmd, run = sys.argv[1], sys.argv[2]
    if cmd == "export":
        cmd_export(run)
    elif cmd == "judge":
        v = int(sys.argv[sys.argv.index("--votes") + 1]) if "--votes" in sys.argv else 6
        cmd_judge(run, v)
    elif cmd == "catch":
        cmd_catch(run)
    elif cmd == "report":
        cmd_report(run)
    elif cmd == "sheet":
        cmd_sheet(run)
    else:
        sys.exit(__doc__)
