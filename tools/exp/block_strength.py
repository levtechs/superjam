#!/usr/bin/env python3
"""How strongly does each block change its sound? Measures with the same tools an agent has.

    python3 tools/exp/block_strength.py session DIR [--section ID] [--slider X] [--wav OUTDIR] [--json OUT]
    python3 tools/exp/block_strength.py recipes [--slider X] [--json OUT]

`session`: every block in the project's chains, rendered on its target with the block at 0 and at its current
slider (or --slider), at matched loudness, as the app plays it (render_and_measure). `--section` makes that
song section the loop first, so run it on a scratch copy: it changes the copy's loop. `--wav` also writes the
target with the block off and on (export_wav with bypass) for listening.

`recipes`: each ready-made recipe made in a fresh scratch project on the practice loop, measured at its default
slider and at the end of the slider.

The numbers per block: the largest octave-band change (dB), crest (dB), punch (dB), width, sustain (%),
loudness range (dB), the loudness change before matching (dB), the difference signal against the dry sound
(dB below the dry sound; -40 means almost nothing changed, -10 is a clear change) and the strongest added
harmonic on clean tones (probe_block, dB below the tone). Never plays sound.
"""
import argparse, json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SJ = os.environ.get("SJ_BIN", str(ROOT / "target/debug/sj"))
BANDS = ["band_sub_db", "band_low_db", "band_lowmid_db", "band_mid_db", "band_presence_db", "band_air_db"]


def call(session, tool, args):
    env = dict(os.environ, SJ_AS="agent")
    p = subprocess.run([SJ, "call", tool, json.dumps(args), "--json", "--session", str(session)], capture_output=True, text=True, env=env)
    try:
        d = json.loads(p.stdout)
    except json.JSONDecodeError:
        raise RuntimeError(f"{tool}: {p.stdout[-400:]} {p.stderr[-400:]}")
    return d


def strength(session, block, slider):
    d = call(session, "render_and_measure", {"block": block, "slider": slider, "picture": False})
    if not d.get("ok", True) or not d.get("data"):
        return {"error": d.get("text", "")[:300]}
    data, text = d["data"], d.get("text", "")
    dl, b = data["delta"], data["before"]
    m = re.search(r"Difference signal: (-?[\d.]+) dB", text)
    out = {
        "band": max((dl[k] for k in BANDS), key=abs),
        "band_at": max(BANDS, key=lambda k: abs(dl[k])).replace("band_", "").replace("_db", ""),
        "crest": dl["crest_db"],
        "punch": dl["punch_db"],
        "width": dl["width"],
        "sustain_pct": 100 * dl["sustain_ms"] / b["sustain_ms"] if b["sustain_ms"] > 1 else 0.0,
        "range": dl["range_db"],
        "level": data.get("level_change_db", 0.0),
        "diff": float(m.group(1)) if m else None,
        "silent": b["lufs"] < -100,
    }
    p = call(session, "probe_block", {"block": block, "slider": slider})
    hd = (p.get("data") or {}).get("harmonics_db")
    out["harm"] = hd if isinstance(hd, (int, float)) else None
    return out


def row(name, slider, s):
    if "error" in s:
        return f"{name:28s} {slider:+.2f}  ERROR {s['error']}"
    f = lambda x, w=6, p=1: (f"{x:+{w}.{p}f}" if x is not None else " " * (w - 1) + "-")
    return (f"{name:28s} {slider:+.2f} band {f(s['band'])} ({s['band_at']:8s}) crest {f(s['crest'])} punch {f(s['punch'])} "
            f"width {f(s['width'],6,2)} sustain {f(s['sustain_pct'],5,0)}% range {f(s['range'])} level {f(s['level'])} "
            f"diff {f(s['diff'],6,1)} harm {f(s['harm'],6,1)}" + ("  SILENT TARGET" if s["silent"] else ""))


def chains(session):
    st = json.loads((Path(session) / "state.json").read_text())
    for target, slots in st.get("chains", {}).items():
        for sl in slots:
            yield target, sl


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["session", "recipes"])
    ap.add_argument("dir", nargs="?")
    ap.add_argument("--section")
    ap.add_argument("--slider", type=float)
    ap.add_argument("--wav")
    ap.add_argument("--json")
    a = ap.parse_args()
    results = []
    if a.mode == "session":
        sess = Path(a.dir)
        if a.section:
            call(sess, "set_song_loop", {"section": a.section})
        for target, sl in chains(sess):
            sliders = [a.slider] if a.slider is not None else [sl["slider"], 1.0] if abs(sl["slider"] - 1) > 0.01 else [1.0]
            for x in sliders:
                s = strength(sess, sl["block"], x)
                results.append({"block": sl["block"], "target": target, "version": sl["version"], "slider": x, **s})
                print(row(f"{target}/{sl['block']} v{sl['version']}", x, s), flush=True)
            if a.wav:
                w = Path(a.wav)
                w.mkdir(parents=True, exist_ok=True)
                call(sess, "export_wav", {"target": target, "bypass": [sl["block"]], "path": str(w / f"{sl['block']}-off.wav")})
                call(sess, "export_wav", {"target": target, "path": str(w / f"{sl['block']}-on.wav")})
    else:
        sys.path.insert(0, str(ROOT / "crates/sj"))
        names = re.findall(r'recipe!\("([^"]+)"\)', (ROOT / "crates/sj/src/guide.rs").read_text())
        tmp = Path(tempfile.mkdtemp(prefix="recipes-", dir=os.environ.get("TMPDIR")))
        try:
            for n in names:
                sess = tmp / f"{n}.sj"
                sess.mkdir()
                d = call(sess, "create_block", {"recipe": n})
                if not d.get("ok", True) or not (sess / "state.json").exists() or not any(True for _ in chains(sess)):
                    print(f"{n:28s} NOT INSTALLED: {d.get('text','')[:300]}")
                    results.append({"recipe": n, "error": d.get("text", "")[:500]})
                    continue
                m = json.loads((ROOT / f"crates/sj/recipes/{n}.json").read_text())
                dflt = m["slider"].get("default", 0.5)
                for x in ([a.slider] if a.slider is not None else [dflt, 1.0] + ([-1.0] if m["slider"].get("bipolar") else [])):
                    s = strength(sess, n, x)
                    results.append({"recipe": n, "target": m["target"], "slider": x, **s})
                    print(row(f"{m['target']}/{n}", x, s), flush=True)
                shutil.rmtree(sess, ignore_errors=True)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    if a.json:
        Path(a.json).write_text(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
