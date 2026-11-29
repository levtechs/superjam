#!/usr/bin/env python3
"""Gives each sound request to a fresh agent that can only use the `sj` tools, and records what happened.

    run.py NAME [--exp no_recipes|no_feedback] [--model claude-agent/sonnet] [--jobs 4] [--only p01,p02] [--prompts FILE]

Each run gets its own session folder under <data>/experiments/NAME/<id>/, so runs cannot see each other.
"""
import argparse, concurrent.futures, json, os, pathlib, shutil, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[2]
DATA = pathlib.Path(os.environ.get("SJ_DATA", os.path.expanduser("~/Library/Application Support/superjam")))
OC = os.path.expanduser("~/.claude/skills/opencode-subagents/oc.sh")

BRIEF = """You are a sound designer working inside SuperJam, an app where an agent builds audio effect "blocks" for a musician. You cannot hear. Your only tool is this command, run with the shell from the current folder:

  ./sj call <tool> '<json arguments>'

`./sj tools` lists the tools. `./sj call get_guide` is the guide: read it first.

The musician typed this request: "{words}"
It is about the {target} sound.

Build one block that does what they asked, on the right target, with a short name they would understand on a pedal. Work until create_block or revise_block reports the block installed. Then, if what the tool reports shows it does not do what was asked, revise it, at most twice. Stop after 8 build attempts in total even if nothing was installed.

Rules: use only that command. Do not read, search or edit any other files. Do not use the web. Do not ask questions; nobody can answer. When done, reply with three lines: the block id (or "none"), one sentence on what it does, one sentence on what you are least sure about."""


def one(p, a, out):
    run = out / p["id"]
    if (run / "result.json").exists():
        return json.loads((run / "result.json").read_text())
    if run.exists():
        shutil.rmtree(run)
    (run / "session").mkdir(parents=True)
    wrapper = run / "sj"
    wrapper.write_text(f'#!/bin/sh\nexport SJ_SESSION="{run}/session"\nexport SJ_EXP="{a.exp}"\nexport SJ_AS=agent\nexec "{a.bin}" "$@"\n')
    wrapper.chmod(0o755)
    t0 = time.time()
    cmd = [OC, "-m", a.model, "-a", "build", "-t", f"exp {a.name} {p['id']}", "-C", str(run), "-T", str(a.timeout), "--hide", BRIEF.format(**p)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    secs = time.time() - t0
    (run / "agent.txt").write_text(r.stdout + "\n--- stderr ---\n" + r.stderr[-4000:])
    res = summarise(p, run, secs, a)
    (run / "result.json").write_text(json.dumps(res, indent=1))
    print(f"{p['id']} {'ok ' if res['installed'] else 'NONE'} builds={res['builds']} compile_fail={res['compile_fails']} check_fail={res['check_fails']} to_sound={res['seconds_to_sound']} total={secs:.0f}s  {res.get('block') or ''}", flush=True)
    return res


def summarise(p, run, secs, a):
    log = run / "session" / "log.jsonl"
    rows = [json.loads(l) for l in log.read_text().splitlines()] if log.exists() else []
    builds = [r for r in rows if r.get("tool") in ("create_block", "revise_block")]
    calls = [r for r in rows if r.get("call")]
    oks = [r for r in builds if r.get("ok")]
    first_ok = oks[0] if oks else None
    first = rows[0]["t"] if rows else None
    state = {}
    sp = run / "session" / "state.json"
    if sp.exists():
        state = json.loads(sp.read_text())
    chains = state.get("chains", {})
    placed = [(t, s["block"], s["version"]) for t, c in chains.items() for s in c]
    stages = {}
    for r in builds:
        stages[r["stage"]] = stages.get(r["stage"], 0) + 1
    last_ok = oks[-1] if oks else None
    return {
        "id": p["id"], "words": p["words"], "asked_target": p["target"], "exp": a.exp, "model": a.model,
        "installed": bool(placed), "block": placed[-1][1] if placed else None, "target": placed[-1][0] if placed else None,
        "version": placed[-1][2] if placed else None, "blocks_placed": len(placed),
        "builds": len(builds), "stages": stages,
        "compile_fails": stages.get("compile", 0), "check_fails": stages.get("check", 0),
        "other_fails": stages.get("load", 0) + stages.get("manifest", 0),
        "builds_before_first_ok": builds.index(first_ok) if first_ok else None,
        "seconds_to_sound": round((first_ok["t"] - first) / 1000) if first_ok and first else None,
        "checks_passed": (last_ok or {}).get("extra", {}).get("checks_passed"),
        "hidden_fails": (last_ok or {}).get("extra", {}).get("fails"),
        "warns": (last_ok or {}).get("extra", {}).get("warns"),
        "used_recipe": any(r.get("recipe") for r in builds),
        "calls": len(calls), "call_names": [r["call"] for r in calls], "agent_seconds": round(secs),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name")
    ap.add_argument("--exp", default="")
    ap.add_argument("--model", default="claude-agent/sonnet")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--only", default="")
    ap.add_argument("--prompts", default=str(pathlib.Path(__file__).with_name("prompts.json")))
    ap.add_argument("--timeout", type=int, default=1200)
    ap.add_argument("--bin", default=str(DATA / "bin" / "sj-exp"))
    a = ap.parse_args()
    prompts = json.loads(pathlib.Path(a.prompts).read_text())
    if a.only:
        keep = set(a.only.split(","))
        prompts = [p for p in prompts if p["id"] in keep]
    out = DATA / "experiments" / a.name
    out.mkdir(parents=True, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        res = list(ex.map(lambda p: one(p, a, out), prompts))
    (out / "results.json").write_text(json.dumps(res, indent=1))
    n = len(res)
    ok = sum(r["installed"] for r in res)
    builds = sum(r["builds"] for r in res)
    print(f"\n{a.name}: {ok}/{n} ended with a block installed; {builds} builds, {sum(r['compile_fails'] for r in res)} compile failures, {sum(r['check_fails'] for r in res)} check failures")


if __name__ == "__main__":
    main()
