#!/usr/bin/env python3
"""Copies the songs the agents wrote overnight into the projects folder, so each
opens in SuperJam from the project menu ("Open another").

    python3 tools/demo_projects.py            # into SuperJam's own projects folder
    python3 tools/demo_projects.py DIR        # into DIR/projects (for tests)

Nothing is overwritten: a project that already exists is left alone, apart from
the wording on its effect cards, which is kept in step with this file.
"""
import json, os, shutil, sys
from pathlib import Path

DATA = Path(os.environ.get("SJ_DATA", Path.home() / "Library/Application Support/superjam"))
SONGS = [
    ("fromjam", "Demo - Two Bars of Sunday (your takes)"),
    ("rise", "Demo - Rise"),
    ("funk", "Demo - Dorian Sauce"),
    ("bossa", "Demo - Last Tram to Lapa"),
    ("trade", "Demo - Tres Vozes (horns trade solos)"),
]
# log.jsonl is how the agent made the song: dozens of lines that mean nothing to a new player.
SKIP = {"renders", "cache", "tmp", "lock", "seen-agent.json", "seen-human.json", "exports", "log.jsonl"}

# What each effect's card says. The agents wrote their descriptions for other
# engineers ("bus compression", "260 Hz"); these say the same in a player's words.
PLAIN = {
    "fromjam": {
        "bass-pocket": "Moves the bass down out of the guitar's way into its own low pocket, with a little grit so it stays audible on small speakers.",
        "kit-glue": "Presses the kit together and thickens it, so the drums feel like one loud live kit under a busy guitar.",
        "jam-amp": "Turns your dark, clean jam recording into a rock rhythm sound: clears the mud that fights the bass and adds grit and bite, so your playing cuts through.",
        "take-spread-a": "Places your main take left of centre with a very short echo on the right, so it stops piling up in the middle with the bass and kick.",
        "take-spread-b": "For your second take in the choruses: pushes it to the other side, so the two takes become one wide double-tracked guitar.",
        "lead-air": "Echoes in time with the song, left and right, into a small hall, so the hook floats above your takes instead of fighting them.",
        "mix-finish": "The final polish on the whole song: a gentle squeeze, a little less boxiness and a touch of air on top.",
    },
    "rise": {
        "bass-growl": "Keeps the low end clean and adds a growl on top, so the bass line comes through on small speakers and leaves room for the riff.",
        "drum-smash": "Adds a crushed copy of the kit under the clean one, so the drums hit like a band in a room.",
        "riff-amp": "A small rock amp and speaker for the clean riff: a tidier low end, and grit that grows into crunch as you turn it up.",
        "keys-spread": "Spreads the keys left and right with a slow shimmer and thins their low end, so they widen the band without crowding the bass and riff.",
        "lead-echo": "Echoes on the left and right at different times, each repeat darker, so the melody floats above the band.",
        "mix-glue": "Holds the whole band together: a gentle squeeze, a little less boxiness and a little more air on top.",
    },
    "funk": {
        "bass-bite": "Gives the bass some bite and a firmer bottom, so you can hear it on small speakers and it stays under the guitar.",
        "drum-glue": "Makes the whole kit hit harder and fatter, and brings the hi-hat forward.",
        "gtr-chop": "Thins out the guitar's low end and adds a gritty crunch, so it sits above the bass.",
        "organ-wide": "Warms the organ up a little and spreads it wide between left and right.",
        "lead-space": "Echoes and a short reverb that put the lead in a space behind the guitar.",
        "mix-glue": "Presses the whole band gently together and makes the mix a little wider.",
    },
    "bossa": {
        "upright-thump": "Makes the electric bass feel like an upright: shorter, rounder notes with a soft thump and less string brightness.",
        "brush-room": "A small, dark wooden room around the kit for the brushes and rim clicks. The kick stays dry and tight.",
        "nylon-body": "Turns the clean electric guitar toward a soft, round nylon-string sound: gentler picking, a warm body, less top.",
        "suitcase-pan": "The swaying left-right wobble of an old electric piano, which spreads the chords away from the melody in the middle.",
        "night-echo": "A dark echo bouncing left and right, with a soft reverb behind the lead, so the melody floats over the band.",
        "late-glue": "Presses the band gently together and warms it a touch, so it sounds like one relaxed late-evening take.",
    },
}
# Knob names in a player's words.
LABELS = {"Threshold": "Squeeze from", "Release": "Let go", "Feedback": "Repeats", "Low cut": "Thin the lows", "Decay": "Length", "Rate": "Speed", "Time": "Echo gap"}


def plain_words(dst, name):
    """Rewrites the description and knob names of every version of each effect in a demo project."""
    n = 0
    for block, text in PLAIN.get(name, {}).items():
        for mf in sorted((dst / "blocks" / block).glob("v*/manifest.json")):
            m = json.loads(mf.read_text())
            before = json.dumps(m, sort_keys=True)
            m["description"] = text
            for o in m.get("options", []):
                o["label"] = LABELS.get(o.get("label"), o.get("label"))
            if json.dumps(m, sort_keys=True) != before:
                mf.write_text(json.dumps(m, indent=1))
                n += 1
    return n


def kept(dst):
    """A demo is a finished song: mark it as the kept one, so no "song draft" banner waits on it."""
    song = dst / "song.json"
    if not song.exists():
        return False
    rev = json.loads(song.read_text()).get("rev", 0)
    acc = dst / "accepted-song.json"
    was = json.loads(acc.read_text()) if acc.exists() else None
    if was and was.get("rev") == rev:
        return False
    if was is None:
        return False  # no record counts as kept already
    acc.write_text(json.dumps({"rev": rev, "by": "human"}, indent=2))
    return True


def main():
    home = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else DATA
    projects = home / "projects"
    projects.mkdir(parents=True, exist_ok=True)
    for name, title in SONGS:
        src = DATA / "songs" / name / "session-v2"
        if not src.is_dir():
            src = DATA / "songs" / name / "session"
        dst = projects / f"{title}.sj"
        if not (src / "song.json").exists():
            print(f"skipped {name}: no song at {src}")
            continue
        if dst.exists():
            n = plain_words(dst, name)
            k = kept(dst)
            print(f"left alone (already there): {dst.name}" + (f"; reworded {n} effect cards" if n else "") + ("; song marked as kept" if k else ""))
            continue
        shutil.copytree(src, dst, ignore=lambda d, names: [n for n in names if n in SKIP])
        # The window opens on the whole song's first part, not on whatever the agent looped last.
        st = json.loads((dst / "state.json").read_text())
        song = json.loads((dst / "song.json").read_text())
        order = song.get("order") or [s["id"] for s in song.get("sections", [])]
        if order:
            st.setdefault("loop", {})["section"] = order[0]
            st["rev"] = st.get("rev", 0) + 1
            (dst / "state.json").write_text(json.dumps(st, indent=1))
        plain_words(dst, name)
        kept(dst)
        print(f"made {dst.name}")


if __name__ == "__main__":
    main()
