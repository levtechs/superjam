# Dogfood: a remix of a pop song written with the `superjam` package

The night of 30 November 2026, by the sounds worker. I did what tomorrow's test agent will do with a pop song:
separate it, measure it, and write a short remix where everything that can be an event is an event. I used the
`superjam` package and `target/debug/sj run`. Everything stayed in a scratch folder outside the repo: the source,
the stems, the projects (`SJ_SESSION`, `SJ_PROJECTS` and `SJ_DATA` all pointed there) and the script. The source
is a commercial song, so no file, lyric or name from it is in the repo. The script is in the appendix, with the
source paths as variables.

## What the remix is

34 bars, 0:48 plus tails (0:53 rendered). The original is 159.88 bpm in F minor; the remix is 172 bpm, +1 semitone.

| Section | Bars | Tempo | What plays |
|---|---|---|---|
| intro | 6 | 159.88 | The original's own intro (5 bars of the mix as one audio clip), then 1 bar as a **tape stop** (`speed=(1, 0)`) |
| build | 8 | 172 | The original's band stem stretched to 172 (`bpm=159.88`) and +1 semitone, behind a `filter` whose `fx:filter.cutoff` curve opens 250 to 16000 Hz. A **pitched hook** from the vocal plays 1/4, then 1/8, then 1/16 and climbs a semitone per bar. A snare roll speeds up (1/4, 1/8, 1/16). `riser-8s`. A **reversed vocal swell** ends on the drop |
| drop-a, drop-b | 8 + 8 | 172 | **One vocal clip of 16 source bars** (with a one-beat pickup) running across both drops; **vocal chops** from `sj.slices` hit as rows; `kit:club` drums; a `reese` and a `sub`, both **ducked by the kick**; `impact` and `crash` on the downbeat |
| outro | 4 | 172 | Four-on-the-floor kick and hats; a `level` curve on the group bus fades it out |

Sounds made from the vocal stem:
- `sj.slices("chops", vocals.wav, [...])`: 4 syllables, cut at measured note boundaries.
- `sj.sampler("hookvox", zones=[{file, root: "F4", start_s, len_s: 0.72}])`: one held vocal note, played as
  pitched notes.

Routing: a return bus `Verb` (`reverb` at 1), fed by sends from the vocal tracks, snare and FX; a group bus `Mix`
(`limit` at 0.4) that every track goes through.

## Results (version 6)

| | intro | build | drop-a | drop-b | outro | whole |
|---|---|---|---|---|---|---|
| Loudness (LUFS) | -14.5 | -12.4 | -10.8 | -10.7 | -17.8 (fades) | -11.8 |

- **Peaks and limiting:** peak -3.2 dBFS and crest 11.6 dB; nothing reached the safety limiter.
- **Pink balance:** 32 Hz +5.7, 63 Hz +5.7, 1 to 2 kHz -3.4 and -4.3. Before I fixed the mix, the deep band was
  +8.2.
- **Timings, whole remix, 12 tracks, 2 buses:** one `sj run` (submit plus render) took **3.6 to 9.8 s**. Submit
  alone measured 0.0 s. `render_song` took 3.9 to 7.0 s for 0:53. Separation with demucs took 55 s for the 4-minute
  song, done once.
- **The change JSON is about 16,000 bytes** (16,012 for version 4).

Each feature, checked against the WAV (solo renders, and sine-wave stand-ins in their own scratch projects):
- **Stretch and pitch.** The original's intro, a clip at 159.88 in a 159.88 section, spans exactly its 5 bars. The
  band stem (`bpm=159.88` in a 172 section) fills the 8-bar build exactly.
  - **Vocal timing:** syllables of the stretched vocal land within ±10 ms of `source time × 159.88/172` in 7 of 9
    onsets I checked.
  - **Vocal pitch:** a held note measured MIDI 65.99, against 66 expected (F4 +1).
- **An audio clip across several sections plays to its end.** The vocal clip is placed in drop-a and is
  16 source bars long. It sounds from 19.92 s to 42.95 s, through all of drop-b, and its reverb tail runs into the
  outro. The per-track meter shows `Vocal: build -35.2` (the one-beat pickup), `drop-a -13.3` and `drop-b -13.6`.
- **Pitched sampler.** The hook's pitch was measured per note and climbs 66 to 73 as written (plus the +3
  alternate notes). Onsets per bar are 4, 4, 4, 4, 8, 8, 15 and 16; two of the 1/16 notes merge at the 0.72 s zone
  length.
- **Tape stop.** A sine stand-in at 425 Hz with `speed=(1, 0)` over 2 s falls linearly to about 45 Hz at the end.
  It sounds like a tape stop.
- **Reverse.** The reversed swell peaks 0.2 s before the drop and ends on it. In a sine test, reverse, +12
  semitones and `bpm=60` in a 120 section gave exactly double the pitch at half the length.
- **Filter sweep and ducks.** The curve report shows `Band: fx:filter.cutoff 250->16000 in build`. The ducks report
  Bass -9.9 dB against a set depth of -10, and Sub -15.5 against -16.
- **Errors are clear when a value is wrong**, for example `track X: level_db runs from -60 to +12 dB (got -120)`.

## Frictions, most important first

1. **`whole_song=True` left old music in place.** The README says the script then describes the whole song. In
   practice, `replace_all` removed only the tracks, buses and sections the script no longer names. A track it does
   name kept its parts and curves in every section the script stopped writing. I removed the outro bass notes from
   the script, and three renders later the outro still had `Bass -13.3 LUFS`. Settings the script stopped giving
   stayed too: a duck, an fx chain, sends, solo. This is silent and wrong. The render showed it only because the
   per-section meter named the track. **Fixed in the package** (see below).
2. **An mp3 is accepted by submit and fails only at render.** The error was `render_song: cannot open
   …/source.mp3: Ill-formed WAVE file: no RIFF tag found`. Before the fix, nothing said "WAV only", and the draft
   with the bad clip had already been applied. **Fixed in the package**: `t.audio`, `sj.kit`, `sj.sampler` and
   `sj.slices` refuse a file without a RIFF/RF64 WAVE header, before anything is sent, and give the `ffmpeg`
   line to convert it. **Others:** `apply_song_change` should refuse non-WAV audio itself, because MCP agents do
   not go through the package.
3. **No solo or stems in `render_song`.** To check one part I ran the script again into another project with
   `solo=True` on that track (`$R/solo-<Name>.sj`), about 5 s per part. The package has no public list of tracks,
   so the loop used `song._tracks`. A solo render is also measured and limited as a whole song (the solo vocal
   read -10.1 LUFS, with 155 peaks caught by the limiter). Its numbers say where the part sounds, not how loud it
   is in the mix. **Others:** `render_song {"solo": ["Vocal"]}` or `{"stems": true}` would remove five extra
   projects from this job.
4. **Muting by level fails.** My first solo attempt set `level_db=-120` and was refused with `level_db runs
   from -60 to +12 dB (got -120)`. The error is clear. `solo=True` and `mute=True` are the way, but the README
   table shows only `t.set(level_db=, pan=, sound=, out=, fx=[...], sends={bus: db}, ...)`, with the rest hidden in
   `...`. Not changed; it is a small thing.
5. **The README listed role names that are refused.** It said `chords` and `vocal`; the tool warns `role 'vocal'
   is not one of drums, bass, guitar, keys, lead, voice, fx`. **Fixed in the README.**
6. **The submit answer says `Library: kit chops (4 rows) replaced` and `sampler hookvox (1 zones) replaced` on
   every run**, even when nothing changed. That makes the person or agent think the sounds changed. **Others:**
   `apply_song_change` should compare the library entry (files and cuts) and say nothing when it is unchanged.
7. **`speed=(1, 0)` plays only half of `length`.** Speed falls linearly, so position is quadratic: a 1-bar clip at
   speed 1 to 0 uses half a bar of source. This is physically right for a tape stop, but `length` reads like
   "the source I give you". Now documented in the README.
8. **`submit()` and `render()` return their text and do not print it.** Someone reverted my earlier print change
   tonight. A script that does not `print(...)` them shows nothing at all, and that looked like a hang. The README
   examples and the docstrings say it ("Returns (does not print)"), so I left it.
9. **The per-section meter shows tails as levels.** It showed `Hook -31` in drop-a, although the hook has no
   notes there. The header explains it ("the level would only be another section's tail"), but only for silent
   parts with no notes in that section. A part that plays in one section and rings into the next is shown the same
   as a part that plays. Minor.
10. **Outside the stack:** the brief named `~/.cache/sjremix/bin/python`, but the working interpreter is
    `~/.cache/sjremix/venv/bin/python`.

## What I fixed

- `python/superjam/__init__.py`:
  - **`whole_song=True` now means what it says.** For each track and bus the script names, the change also
    empties every section it played in before and no longer writes (`[]` for parts and curves). Every setting it
    no longer gives returns to the default: `out`, `level_db`, `pan`, `mute`, `solo`, `sends`, `fx`, `duck`. It
    compares against the song as it was at `sj.open` (`Song._old`, `Song._forget_old`, `_TRACK_DEFAULTS`,
    `_BUS_DEFAULTS`).
    - Checked live in a scratch project: version 1 had a duck, a drive block, a curve and notes in section b.
      Version 2, without them, answered `Bass: duck, fx changed; changes in b / Bass b: 0 notes (-1), 0 curves
      (-1)`, and song.json kept only section a.
    - In the remix, the stale outro bass went: `Bass outro: 0 notes (-4)`.
    - Dry mode (`SJ_DRY=1`) still builds the change.
  - **WAV check** on every file handed to `audio`, `kit`, `sampler` and `slices`, with the conversion command in the
    error.
- `python/superjam/README.md`:
  - A **Recordings (remixing)** paragraph. It covers: WAV only; `start` and `length` are in source seconds; `bpm=`
    stretches; `semitones=` keeps the length; a clip plays to its end across sections; the tape stop uses half of
    `length`; where a reverse clip ends; slices against sampler.
  - The correct role names.
- The mix, in the script:
  - The kick down 4 dB and the build kick softer; the deep band went from +8.2 to +5.7.
  - The snare at -5, the reese at -6 and the sub at -13.
  - A `level` curve on the group bus for the outro fade.

## What others must fix, most important first

1. **`apply_song_change` with `replace_all`** should itself replace the parts, curves and settings of the tracks
   it names, not only remove unnamed ones. MCP agents send this change without the package and will hit
   friction 1.
2. **Refuse non-WAV audio at `apply_song_change`** (friction 2), with the conversion hint.
3. **`render_song` solo or stems** (friction 3), with numbers measured before the master limiter.
4. **Say nothing about unchanged library entries** (friction 6).
5. **A tail marker in the per-section meter** (friction 9), for example `Hook (tail) -31`.
6. **A master `level` curve** for fades. Today the workaround is a group bus with a `level` curve, as in this
   script. `song.master(...)` is being added tonight; check that it takes curves.

## Appendix: the script

Run with `SRC=<the source as WAV> SJ_SESSION=<scratch>/Remix.sj sj run remix.py`. The stems are from
`demucs --two-stems vocals`. The times (159.88 bpm; first downbeat at 1.386 s; the vocal line from source bar 19;
note cuts at 30.27 s, 30.63 s, 33.46 s, 34.03 s and 44.96 s) were measured on the stems with librosa and an
autocorrelation pitch reader.

```python
"""Remix dogfood: the original intro at its own tempo, then a faster remix a semitone up, built from events."""
import os, time
import superjam as sj

HERE = os.path.dirname(os.path.abspath(__file__))
ST = f"{HERE}/stems/htdemucs/source"
SRC = os.environ["SRC"]                                # the source song, converted to WAV
VOX, INST = f"{ST}/vocals.wav", f"{ST}/no_vocals.wav"

OBPM = 159.88                      # the original, measured on its stems
BEAT = 60 / OBPM
BAR = 4 * BEAT
D0 = 0.26 + 3 * BEAT               # first downbeat in the source (s)
def sbar(n):                       # source seconds of source bar n (0-based)
    return D0 + n * BAR

NEW = 172.0
UP = 1

song = sj.open(whole_song=True)
song.set(title="Remix dogfood", key="F# minor", style="club")
song.section("intro", bars=6, tempo=OBPM)
song.section("build", bars=8, tempo=NEW, chords="F#m | F#m | D | E")
song.section("drop-a", bars=8, tempo=NEW, chords="F#m | F#m | D | E")
song.section("drop-b", bars=8, tempo=NEW, chords="F#m | F#m | D | E")
song.section("outro", bars=4, tempo=NEW, chords="F#m | F#m | D | E")
song.order = ["intro", "build", "drop-a", "drop-b", "outro"]
DROPS = ["drop-a", "drop-b"]

song.bus("Verb", fx=[sj.fx("reverb", 1.0, size=2.5, decay=2.5)], level_db=-4, out="Mix")
mix = song.bus("Mix", fx=[sj.fx("limit", 0.4)], level_db=-3)
mix.curve("level").ramp(sj.at("outro", 1), sj.at("outro", 4, 4), -3, -18)

# ---- the original: its intro as it is, ending in a tape stop
orig = song.track("Original", role="fx", out="Mix")
orig.audio(sj.at("intro", 1), SRC, start=sbar(0), length=5 * BAR, fade_out=0.01)
orig.audio(sj.at("intro", 6), SRC, start=sbar(5), length=BAR, speed=(1, 0), fade_in=0.005, clip="tapestop")

# ---- the original's band, faster and a semitone up, under the build behind a filter that opens
band = song.track("Band", role="keys", out="Mix", level_db=-9, fx=[sj.fx("filter", 1.0, mode=0, resonance=0.3)])
band.audio(sj.at("build", 1), INST, start=sbar(4), length=8 * BAR, bpm=OBPM, semitones=UP, fade_out=0.05)
band.curve("fx:filter.cutoff").ramp(sj.at("build", 1), sj.at("drop-a", 1), 250, 16000, "exp")

# ---- a whole vocal line that runs across both drops (16 source bars, with a one-beat pickup)
line = song.track("Vocal", role="voice", out="Mix", level_db=1).send("Verb", -14)
line.audio(sj.at("drop-a", 1) - sj.beats(1), VOX, start=sbar(19) - BEAT, length=16 * BAR + BEAT,
           bpm=OBPM, semitones=UP, fade_out=0.3)

# ---- chops: slices of the vocal (a kit) and one sustained note as a pitched sampler
cut = lambda a, b: (a - 0.02, b + 0.04)
chops = sj.slices("chops", VOX, [(*cut(30.27, 30.51), "a"), (*cut(30.63, 30.89), "b"),
                                 (*cut(34.03, 34.22), "c"), (*cut(33.46, 33.81), "d")])
voice = sj.sampler("hookvox", zones=[{"file": VOX, "root": "F4", "start_s": 44.96, "len_s": 0.72}], release_s=0.06)

hook = song.track("Hook", sound=voice, role="voice", out="Mix", level_db=-7).send("Verb", -10)
# the hook repeats faster through the build (1/4, 1/8, 1/16) and climbs a semitone per bar
for b in song.bars("build"):
    step = "1/4" if b <= 4 else "1/8" if b <= 6 else "1/16"
    for i, pos in enumerate(song.grid("build", step, bars=[b])):
        hook.note(pos, 66 + (b - 1) + (3 if i % 2 else 0), len=step, vel=70 + 5 * b)

stab = song.track("Chops", sound=chops, role="voice", out="Mix", level_db=-2).send("Verb", -12)
for s in DROPS:
    for b in (2, 4, 6, 8):
        for step, row in ((0, "a"), (3, "b"), (6, "c"), (10, "d"), (12, "c")):
            stab.hit(sj.at(s, b) + sj.beats(step / 4), row, vel=100)

# ---- reversed swell into the drop
swell = song.track("Swell", role="fx", out="Mix", level_db=-2).send("Verb", -6)
swell.audio(sj.at("build", 8), VOX, start=44.96, length=60 / NEW * 4, reverse=True, semitones=UP, fade_in=0.4, fade_out=0)

# ---- drums
dr = "kit:club"
kick = song.track("Kick", sound=dr, role="drums", out="Mix", level_db=-4)
snare = song.track("Snare", sound=dr, role="drums", out="Mix", level_db=-5).send("Verb", -16)
hats = song.track("Hats", sound=dr, role="drums", out="Mix", level_db=0)
fx = song.track("FX", sound=dr, role="fx", out="Mix", level_db=-4).send("Verb", -10)
for s in DROPS + ["outro"]:
    if s == "outro":
        kick.pattern(s, "x...x...x...x...", "kick", vel=110); hats.pattern(s, "..x...x...x...x.", "hat", vel=100); continue
    kick.pattern(s, "x.........x.....", "kick", vel=118)
    snare.pattern(s, "....x.......x...", "snare", vel=110)
    hats.pattern(s, "..x...x...x...xx", "hat", vel=110, accent=120)
kick.pattern("build", "x.......x.......", "kick", vel=80, bars=[1, 2, 3, 4, 5, 6])
# a snare roll that speeds up over the build
for b in range(5, 9):
    step = "1/4" if b == 5 else "1/8" if b == 6 else "1/16"
    for pos in song.grid("build", step, bars=[b]):
        snare.hit(pos, "snare-tight", vel=45 + 8 * (b - 4))
fx.hit(sj.at("build", 1), "riser-8s", vel=100)
fx.hit(sj.at("drop-a", 1), "impact", vel=120)
fx.hit(sj.at("drop-a", 1), "crash", vel=110)
fx.hit(sj.at("drop-b", 1), "crash", vel=100)

# ---- bass, ducked by the kick
bass = song.track("Bass", sound="reese", role="bass", out="Mix", level_db=-6).duck(by="Kick", depth=0.7, release="1/8")
roots = {"F#m": "F#2", "D": "D2", "E": "E2"}
subs = {"F#m": "F#1", "D": "D1", "E": "E1"}
for s in DROPS:
    for pos, ch in song.chords_of(s):
        bass.note(pos, roots[ch], len="1 bar", vel=100)
sub = song.track("Sub", sound="sub", role="bass", out="Mix", level_db=-13).duck(by="Kick", depth=0.85, release="1/8")
for s in DROPS:
    for pos, ch in song.chords_of(s):
        sub.note(pos, subs[ch], len="1 bar", vel=100)

ONLY = [x for x in os.environ.get("ONLY", "").split(",") if x]   # solo renders: run into another project
if ONLY:
    for n, tr in song._tracks.items():
        if n in ONLY:
            tr.set(solo=True)
    song.set(title="solo " + ",".join(ONLY))
t = time.time()
print(song.submit(note="remix dogfood"))
print(f"[submit {time.time() - t:.1f}s, change {len(__import__('json').dumps(song.change()))} bytes]")
t = time.time()
print(song.render())
print(f"[render {time.time() - t:.1f}s]")
```
