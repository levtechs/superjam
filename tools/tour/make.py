#!/usr/bin/env python3
"""Make the SuperJam tour video from pictures of the real window.

    python3 tools/tour/make.py capture   # drive the window, write docs/tour/stills/*.png
    python3 tools/tour/make.py film      # stills + captions + soundtrack -> docs/tour/tour.mp4
    python3 tools/tour/make.py frames DIR # last frame of each shot -> DIR, for checking
    python3 tools/tour/make.py all       # capture, then film

capture runs tools/tour/scripts/NN.txt in order with the frozen runner (drive-review) on a fresh
project folder. Each run reopens the same project, so the steps build one evening's work.
film never plays sound: it only writes the file.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
STILLS = Path(os.environ.get("TOUR_STILLS", ROOT / "docs/tour/stills"))
OUT = ROOT / "docs/tour/tour.mp4"
APP = Path.home() / "Library/Application Support/superjam"
RUNNER = APP / "bin/drive-review"
FFMPEG = "/opt/homebrew/bin/ffmpeg"
SONGS = [APP / "songs/fromjam/out2/song.wav", APP / "songs/funk/out2/song.wav"]
FONT = "/System/Library/Fonts/Avenir Next.ttc"  # index 2 = Demi Bold, 7 = Regular

W, H, FPS = 1920, 1080, 24
FADE = 0.6  # cross-fade between beats, seconds
CAP_H = 190  # caption bar height
PIC_W, PIC_H = 1440, 900  # window picture area (1920x1200 scaled to 0.75)

# Boxes are in window-picture pixels (1920x1200). zoom = how far the slow push-in goes; a pair
# (start, end) starts already zoomed on the boxes (15-export: keeps the long scratch-folder path in
# the status line out of the picture).
# Each beat: (step label, [(still, seconds, boxes, zoom)], caption)
BEATS = [
    ("1", [("01-practice", 8.5, [(285, 18, 830, 64), (270, 128, 530, 164)], 1.10)],
     "First open: press Play and a practice drummer plays along.\n"
     "Pick the style under Band plays and drag Tempo to suit you."),
    ("2", [("02-kept", 9.5, [(33, 302, 632, 510), (15, 1155, 1000, 1190)], 1.08)],
     "Turn Listen on and just play. When a phrase is good, press K:\n"
     "\u201cNew idea A: kept 4 bars at 90 bpm\u201d, and a card for it."),
    ("3", [("03-card", 9.0, [(33, 302, 632, 470)], 1.25)],
     "The card shows the chords it read from your playing,\n"
     "and a drummer and a bass player you change with one click."),
    ("4", [("04-lead", 5.0, [(110, 128, 262, 164), (1520, 128, 1890, 166)], 1.0),
           ("05-voice", 5.5, [(33, 470, 632, 545)], 1.15)],
     "Add a part on top: set Keep as to Lead, play, press K.\n"
     "A sung line works the same way with Keep as Voice."),
    ("5", [("07-dropped", 8.0, [(645, 302, 1240, 510), (1252, 302, 1850, 530)], 1.06)],
     "More ideas: play another riff (idea B), or drop in a recording\n"
     "you already have (idea C). It finds the tempo and chords."),
    ("6", [("08-drums-busier", 6.0, [(30, 130, 1030, 525), (1415, 195, 1840, 290)], 1.08),
           ("09-tap", 5.5, [(30, 160, 1015, 192)], 1.10)],
     "Drums tab: a real drummer\u2019s groove. One click makes it busier,\n"
     "simpler, half time, swung\u2026 or tap your own beat with F, J and H."),
    ("7", [("10-agent-drafts", 7.0, [(160, 655, 545, 890), (1376, 925, 1890, 1015)], 1.10),
           ("11-without", 5.0, [(655, 22, 932, 58), (160, 655, 545, 890)], 1.06)],
     "Ask your agent for a sound in plain words: \u201cmake the kick punchier\u201d.\n"
     "It arrives as a draft with one slider. Hear Without, then Keep or Discard."),
    ("8", [("12-song-draft", 8.5, [(15, 76, 1900, 146)], 1.0)],
     "Then ask the agent to write the rest of the song. Its changes wait\n"
     "in the song draft bar: Hear the song, then Keep song changes."),
    ("9", [("14-song-playing", 6.5, [(30, 130, 1890, 565)], 1.06),
           ("15-export", 6.0, [(598, 132, 810, 165)], (1.3, 1.4))],
     "Song tab: every part on one timeline. Change the Order,\n"
     "Play the whole song, and Export it as a WAV file."),
]
END_SECONDS = 9.0
END_TITLE = "SuperJam: jam first, then let your agent finish the song"
END_LINES = [
    "python3 tools/install.py",
    "open dist/SuperJam.app",
    "then read docs/getting-started.md",
]
END_NOTE = "Music: the song an agent built around the owner\u2019s own two takes (songs/fromjam)."

ORANGE = (255, 122, 26)
BG = (16, 16, 18)


def font(size, bold=True):
    return ImageFont.truetype(FONT, size, index=2 if bold else 7)


# ---------------------------------------------------------------- capture

def capture():
    work = Path(tempfile.mkdtemp(prefix="sj-tour-"))
    proj, shots = work / "projects", work / "out"
    proj.mkdir()
    shots.mkdir()
    for script in sorted((HERE / "scripts").glob("*.txt")):
        print("running", script.name, flush=True)
        r = subprocess.run([str(RUNNER), str(script), "--projects", str(proj), "--out", str(shots)],
                           capture_output=True, text=True)
        (work / (script.stem + ".log")).write_text(r.stdout + r.stderr)
        if r.returncode != 0:
            sys.exit(f"{script.name} failed, see {work / (script.stem + '.log')}")
    STILLS.mkdir(parents=True, exist_ok=True)
    for p in sorted(shots.glob("*.png")):
        shutil.copy(p, STILLS / p.name)
    print("stills in", STILLS, "; runner logs in", work)


# ---------------------------------------------------------------- frames

def caption_bar(text, label):
    bar = Image.new("RGB", (W, CAP_H), (10, 10, 12))
    d = ImageDraw.Draw(bar)
    d.rectangle((0, 0, W, 3), fill=ORANGE)
    if label:
        d.text((60, CAP_H // 2), label, font=font(72), fill=ORANGE, anchor="lm")
    f = font(46)
    lines = text.split("\n")
    assert len(lines) <= 2, text
    for ln in lines:
        assert d.textlength(ln, font=f) <= W - 260, f"caption too wide: {ln}"
    y0 = CAP_H // 2 - (len(lines) - 1) * 29
    for i, ln in enumerate(lines):
        d.text((170, y0 + i * 58), ln, font=f, fill=(245, 245, 245), anchor="lm")
    return bar


def boxed(still, boxes):
    """The window picture with highlight boxes drawn on it."""
    im = Image.open(STILLS / f"{still}.png").convert("RGB")
    d = ImageDraw.Draw(im)
    for (x0, y0, x1, y1) in boxes:
        d.rounded_rectangle((x0 - 6, y0 - 6, x1 + 6, y1 + 6), radius=10, outline=ORANGE, width=6)
    return im


def push_crop(t, zoom, boxes, size):
    """Crop rect for time fraction t (0..1): from the whole window toward the boxes' centre."""
    sw, sh = size
    cx = sum((b[0] + b[2]) / 2 for b in boxes) / len(boxes)
    cy = sum((b[1] + b[3]) / 2 for b in boxes) / len(boxes)
    e = t * t * (3 - 2 * t)  # ease in-out
    if isinstance(zoom, tuple):
        z = zoom[0] + (zoom[1] - zoom[0]) * e
        e = 1
    else:
        z = 1 + (zoom - 1) * e
    cw, ch = sw / z, sh / z
    x = min(max(sw / 2 + (cx - sw / 2) * e - cw / 2, 0), sw - cw)
    y = min(max(sh / 2 + (cy - sh / 2) * e - ch / 2, 0), sh - ch)
    return (x, y, x + cw, y + ch)


def shot_frames(still, secs, boxes, zoom, bar):
    plain = Image.open(STILLS / f"{still}.png").convert("RGB")
    marked = boxed(still, boxes)
    n = int(round(secs * FPS))
    for i in range(n):
        t = i / max(n - 1, 1)
        rect = push_crop(t, zoom, boxes, plain.size)
        # boxes fade in over the first second
        a = min(max((i / FPS - 0.5) / 0.6, 0), 1)
        src = Image.blend(plain, marked, a) if a < 1 else marked
        pic = src.resize((PIC_W, PIC_H), Image.BICUBIC, box=rect)
        frame = Image.new("RGB", (W, H), BG)
        frame.paste(pic, ((W - PIC_W) // 2, (H - CAP_H - PIC_H) // 2))
        frame.paste(bar, (0, H - CAP_H))
        yield frame


def end_frames(secs):
    frame = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(frame)
    d.text((W // 2, 300), "Super", font=font(120), fill=(240, 240, 240), anchor="rm")
    d.text((W // 2, 300), "Jam", font=font(120), fill=ORANGE, anchor="lm")
    d.text((W // 2, 450), "jam first, then let your agent finish the song", font=font(64),
           fill=(240, 240, 240), anchor="mm")
    mono = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 46)
    for i, ln in enumerate(END_LINES):
        d.text((W // 2, 600 + i * 72), ln, font=mono if i < 2 else font(46, False),
               fill=(255, 190, 120) if i < 2 else (200, 200, 200), anchor="mm")
    d.text((W // 2, 1000), END_NOTE, font=font(34, False), fill=(150, 150, 150), anchor="mm")
    for _ in range(int(round(secs * FPS))):
        yield frame


def all_segments():
    """List of segments; each a list of frames-generators run back to back."""
    segs = []
    for label, shots, text in BEATS:
        bar = caption_bar(text, label)
        segs.append([lambda s=s, bar=bar: shot_frames(*s, bar) for s in shots])
    segs.append([lambda: end_frames(END_SECONDS)])
    return segs


def frames():
    """Every frame of the film, with a cross-fade at each beat change and between shots."""
    nf = int(FADE * FPS)
    gens = [g for seg in all_segments() for g in seg]
    tail = []
    for gi, g in enumerate(gens):
        fr = list(g())
        if tail:
            for k in range(nf):
                yield Image.blend(tail[k], fr[k], (k + 1) / (nf + 1))
            fr = fr[nf:]
        if gi < len(gens) - 1:
            body, tail = fr[:-nf], fr[-nf:]
        else:
            body, tail = fr, []
        yield from body


def total_seconds():
    n = sum(s[1] for _, shots, _ in BEATS for s in shots) + END_SECONDS
    joins = sum(len(shots) for _, shots, _ in BEATS)
    return n - joins * FADE


# ---------------------------------------------------------------- film

def film():
    song = next((s for s in SONGS if s.exists()), None)
    if song is None:
        sys.exit("no soundtrack found")
    dur = total_seconds()
    OUT.parent.mkdir(parents=True, exist_ok=True)
    cmd = [FFMPEG, "-y", "-v", "error",
           "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
           "-i", str(song),
           "-filter_complex", f"[1:a]atrim=0:{dur:.3f},afade=t=in:d=0.5,"
                              f"afade=t=out:st={dur - 5:.3f}:d=5[a]",
           "-map", "0:v", "-map", "[a]",
           "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p",
           "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart", "-shortest", str(OUT)]
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    n = 0
    for fr in frames():
        p.stdin.write(fr.tobytes())
        n += 1
    p.stdin.close()
    if p.wait() != 0:
        sys.exit("ffmpeg failed")
    print(f"wrote {OUT} ({n} frames, {n / FPS:.1f} s, soundtrack {song})")


def check_frames(out):
    """Write the last frame of every shot (boxes and push-in at full) for a look."""
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    i = 0
    for seg in all_segments():
        for g in seg:
            last = None
            for last in g():
                pass
            i += 1
            last.save(out / f"{i:02d}.jpg", quality=85)
    print("check frames in", out)


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "film"
    if cmd in ("capture", "all"):
        capture()
    if cmd in ("film", "all"):
        film()
    if cmd == "frames":
        check_frames(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp(prefix="sj-tour-check-"))
