# The `superjam` package: write a song in Python, SuperJam plays it

A song script puts **notes, hits, clips, effects and curves** into a SuperJam project. SuperJam turns them into
sound, and the person can open every note, hit and curve in the window and change it without running your script
again. Use it the way you would use your own numpy timeline, with one difference: you place **events**, not samples.

Make sounds (a kick, a riser, a vocal chop, a resampled bass) in any way you like, numpy included, and save them as
WAV files. Then play them from SuperJam as kit rows, sampler zones or audio clips. Write the music itself
(which note, which hit, when, how loud, what moves over time) with this package.

```bash
sj run song.py                    # the package is on PYTHONPATH, the project is $SJ_SESSION
sj run --python ~/venv/bin/python song.py
sj package                        # the folder to put on PYTHONPATH yourself
SJ_DRY=1 python3 song.py          # build the change without sending it
```

## A whole script

```python
import superjam as sj

song = sj.open(whole_song=True)            # whole_song: the script is the whole song (see below); leave False to add to it
song.set(title="Happy (Club)", key="F# major", style="club")
song.section("build-1", bars=8, tempo=169.37, chords="F#m | D | C#m | C#m")
song.section("drop-1", bars=16, tempo=169.37, chords="F#m | D | C#m | C#m")
song.order = ["build-1", "drop-1"]

hits = sj.kit("hits", kick="out/kick.wav", clap={"file": "out/clap.wav", "gain_db": -2})   # your own WAVs
chops = sj.slices("hook", "stems/vocals.wav", [(12.30, 12.71, "hap"), (12.71, 13.05, "py")])
drums = sj.kit("808", folder="~/Downloads/808 Kit")          # a downloaded kit: one row per file (kick-01, ...)
keys = sj.sampler("keys", sfz="~/Downloads/Piano/piano.sfz")  # a downloaded instrument (SFZ)
pad = sj.sampler("pad", folder="~/Downloads/Pad")            # files named by note: C4.wav, "Pad A#3 v80.wav"
song.bus("Verb", fx=[sj.fx("room", 0.6)])

kick = song.track("Kick", sound="kit:club", role="drums")
kick.pattern("drop-1", "x... x... x... x...", "kick", vel=115)

clap = song.track("Clap", sound=hits).send("Verb", -12)
clap.pattern("drop-1", "....x.......x...", "clap")
clap.feel(vary=0.1, loose=3)                           # played, not pasted: each hit a little different

bass = song.track("Wobble", sound="wobble", role="bass").duck(by="Kick", depth=0.8, release="1/8")
for pos, name in song.chords_of("drop-1"):
    bass.note(pos, sj.chord(name, octave=1)[0], len="1/2")
bass.curve("sound:rate").set(sj.at("drop-1", 1), 4).set(sj.at("drop-1", 9), 8)

vox = song.track("Chops", sound=chops)
for b in song.bars("build-1"):                         # a roll that speeds up: 1/4, then 1/8, then 1/16
    step = "1/4" if b <= 4 else "1/8" if b <= 6 else "1/16"
    for i, pos in enumerate(song.grid("build-1", step, bars=[b])):
        vox.hit(pos, "hap" if i % 2 == 0 else "py", vel=70 + 6 * b)

fx = song.track("Build FX", fx=[sj.fx("filter", mode=0)])
fx.audio(sj.at("build-1", 1), "out/riser-8bar.wav", fade_in=0)
fx.curve("fx:filter.cutoff").ramp(sj.at("build-1", 1), sj.at("drop-1", 1), 200, 12000, "exp")

song.reference("happy.mp3")                            # the record you are aiming at (the original, or one in the style)
print(song.submit(note="build and first drop"))        # one draft the person can keep, part by part
print(song.render())                                   # measure it: loudness, bands, punch, movement, against the reference
```

## Time

- `sj.at(section, bar, beat)`: bars and beats count **from 1**. `beat` may be fractional (`2.5` is the "and" of 2).
  Add or take lengths: `sj.at("drop", 4, 4) + "1/8"`, `sj.at("drop", 1) + sj.bars(2)`, `- sj.beats(1)`.
- Lengths: `"1/16"`, `"1/8."` (dotted), `"1/4t"` (triplet), `"2 bars"`, a plain number of beats (`0.5`),
  `sj.beats(n)` or `sj.bars(n)`. Audio clip `start`/`length`/fades are in seconds.
- `song.grid(section, step, bars=[...])` yields every step position. `song.bars(section)` is `range(1, bars+1)`.
- `song.chords_of(section)` gives `(pos, chord name)`, read the way SuperJam reads chord text: bars split by `|`.
  `"F#m D C#m C#m"` without bars plays all four chords in **every** bar.
- A position may be up to one bar before bar 1 (a pickup) and sound rings past the section's end.
- `song.seconds(pos)` and `song.place(seconds)` convert between song seconds and positions.

## Tracks

`song.track(name, sound=, role=, out=, level_db=, pan=, fx=[...])` makes the track or gets it back. Any name, any
number. `role` (drums, bass, guitar, keys, lead, voice, fx; anything else gives a warning) only helps the checks and the window's colours.

| Call | Puts in |
|---|---|
| `t.note(pos, key, len, vel, glide=)` | One note. `key`: `"C#4"`, MIDI number, or a kit row name |
| `t.hit(pos, row, vel)` | One hit of a kit row or slice (`"kick"`, `"hap"`) |
| `t.chord(pos, "Am7", len, vel, octave, strum="1/64")` | The chord's notes, optionally strummed |
| `t.notes(section, "1.1 C4 1/4 90, 1.2.5 E4 1/8 80")` | Notes as text: bar.beat[.sixteenth] key length velocity |
| `t.pattern(section, "x..x ..x.", row, step="1/16", vel, accent, bars=[...])` | A repeating step pattern; sets that row in those bars (calling it again replaces, other rows stay) |
| `t.audio(pos, file, start, length, gain_db, fade_in, fade_out, semitones, bpm, reverse, speed=(a, b), loop_bars)` | A piece of a recording |
| `t.fx(block, slider, **options)`, `t.send(bus, db)`, `t.duck(by=track, depth, release)` | Effects, sends, ducking |
| `t.curve(param).set(pos, v)` / `.ramp(start, end, from, to, "lin"|"exp")` | Change over time |
| `t.curve(param).lfo(start, end, every="1/8", shape="tri", lo, hi, phase=0)` | Wobble in time with the song |
| `t.feel(vary=0.08, loose=0, rows=None)` | Played, not pasted: each note's velocity moves by up to `vary` and its start by up to `loose` ms; the same on every run. `rows` limits it (`["hat", "clap"]`) |
| `t.clear(section)` | Empty the track in that section (before writing it again) |
| `t.set(level_db=, pan=, sound=, out=, fx=[...], sends={bus: db}, ...)` | Change settings; `fx=` replaces the chain |

Notes go into one clip per section (`clip="main"`). Pass another `clip=` name to keep layers apart, and
`t.clip_sound(section, clip, sound)` to play that layer with another sound.

**Recordings (`t.audio`, remixing).** WAV, or MP3, M4A, AAC, AIFF, FLAC or CAF: SuperJam turns those into a WAV in
the project's `sounds` folder when the change goes in (once per file) and says so in its answer.
`start` and `length` are seconds of the *source file*. `bpm=` is the tempo the recording was played at: it is
stretched to the section's tempo, so `length` source seconds take `length * bpm / tempo` of song time.
`semitones=` shifts the pitch without changing the length. A clip plays to its end even across later sections, so
one whole vocal line is one clip. `speed=(1, 0)` is a tape stop: the pitch slides to zero over the clip and only the
first half of `length` is heard. `reverse=True` plays the cut backwards, ending on the cut's first sound: for a
swell into a drop, place it so it ends on the downbeat. Use `sj.slices` for chops you hit as rows and `sj.sampler`
(with `start_s`, `len_s` in a zone) for one chop you play as pitched notes.

**Curve params:** `level` (dB up or down from the track's own `level_db`: 0 = as set, -3 = 3 dB quieter, so a
track at -6 with a level curve at -3 plays at -9; render_song says where it ends up), `pan`, `send:<bus>`, `fx:<block>` (its slider), `fx:<block>.<option>`,
`sound:<control>` (a control of a synth, e.g. `sound:cutoff`), and `sound:pitch` on any synth or `custom:` instrument
(semitones, -48 to 48: it bends every note that sounds, so a siren is one long note with a pitch lfo, a riser a
ramp up, a dive a ramp down). A ramp across sections is split for you. A `set()` holds only to the end of its
own section: it never fills the sections up to the next point. In a section where a param has no curve, it goes
back to the track's own setting (the slider, option, level or pan you gave it), so a sweep in the build never
leaks into the drop and there is no need to reset it.

**Test runs.** `sj run --dry song.py` (or `SJ_DRY=1`) checks the whole change against the project, every
problem at once, and saves nothing: no new version, no library entries, no master change. Without a project it
only writes the change file.

**Wobbles (lfo).** `.lfo(start, end, every, shape, lo, hi)` moves any curve param up and down in time: `every` is a
length (`"1/16"`, `"1/8t"`, `"1 bar"`, beats), `shape` is sine, tri, saw (falls), ramp (rises) or square. Cycles
count from each section's start, so they stay on the beat; inside the lfo it wins over points. A wobble bass:

```python
wob = song.track("Wob", sound="supersaw", fx=[sj.fx("filter", 0.6, mode=0)])
wob.note(sj.at("drop-1", 1), "F#1", len="4 bars")
wob.curve("fx:filter.cutoff").lfo(sj.at("drop-1", 1), sj.at("drop-1", 5), every="1/8", lo=150, hi=2500)
wob.curve("fx:filter.cutoff").lfo(sj.at("drop-1", 5), sj.at("drop-1", 9), every="1/16t", shape="sine", lo=150, hi=4000)
```

**Buses.** `song.bus(name, fx=[...], level_db=, out=)` makes a return or a group; `t.send(bus, db)` feeds a return,
`t.set(out=bus)` routes a track through a group.

**Master.** `song.master(fx=[sj.fx("limit", 0.4, ceiling=-1)], level_db=-1)` sets the chain everything plays
through (the same blocks as tracks; they arrive as drafts the person keeps or not; `fx=` replaces what an agent
put there before, the person's own master blocks stay). SuperJam's own safety limiter still sits after it, and
`render()` says how many dB it took off and for how long.

**Movement and EQ blocks.** The slider is the amount (`fx:<block>` moves it, 0 is off); each option can be a curve
`fx:<block>.<option>`:

| Block | Slider | Options |
|---|---|---|
| `filter` | more closed | `cutoff` 20-20000 Hz (where it closes to), `resonance` 0-1, `mode` 0 darker / 1 thinner / 2 narrow |
| `delay` | more echo | `time` 20-2000 ms, `feedback` 0-0.9 |
| `reverb` | more hall | `size` 0.5-5, `decay` 0.3-12 s |
| `drive` | dirtier | `tone` 1000-16000 Hz, `kind` 0 smooth / 1 harsh |
| `width` | wider | `low` 20-400 Hz (kept in the middle below this) |
| `limit` | louder | `ceiling` -6-0 dB, `release` 20-600 ms |
| `bitcrush` | more crushed | `bits` 2-16, `rate` 500-48000 Hz |
| `gate` | choppier | `step` 20-1000 ms, `duty` 0.1-0.9 |
| `lowcut` | more cut (1 = cut exactly at `freq`) | `freq` 20-1000 Hz (-3 dB there), `slope` 0 = 12 / 1 = 24 / 2 = 48 dB per octave |
| `highcut` | more cut (1 = cut exactly at `freq`) | `freq` 1000-20000 Hz (-3 dB there), `slope` 0 = 12 / 1 = 24 / 2 = 48 dB per octave (a little steeper near the top) |
| `bell` | two-way: -1 = -12 dB, 1 = +12 dB | `freq` 30-16000 Hz (the centre), `q` 0.3-8 (higher is narrower) |
| `shelf` | two-way: -1 = -12 dB, 1 = +12 dB | `freq` 30-16000 Hz (half the gain there), `kind` 0 = low / 1 = high |

A choice is given by its number (`slope=2` for 48 dB per octave); a wrong number or an option out of its range is
refused with the list. A clean high-pass on a kick or vocal: `sj.fx("lowcut", 1, freq=40, slope=2)`.

For a filter sweep, put the filter at slider 1 and move `fx:filter.cutoff`; for a fade in or out of the effect, move
`fx:filter`. A reverb return is a bus with `reverb` at slider 1 and tracks sending to it.

## Sounds

`sound=` takes:
- a built-in instrument or synth (`sj call list_sounds {}` lists them all, with their rows and controls),
- `"kit:club"` (rows: kick, clap, snare, hat, open-hat, crash, impact, riser-4s, siren …) and `"kit:house"`
  (909-style: kick, kick-long, clap, snare, rim, hat, open-hat, ride, crash, shaker, tom-lo/mid/hi, cowbell),
- synths, among them `"808"`: a sub that drops into its note, with `decay` (seconds to fade), `punch` (the
  drop), `drive`, `cutoff`, `glide`. It is mono: overlapping notes slide (`sound:glide` moves the slide time),
- `sj.sound(row, code, length=, kit="sounds", **controls)`: an effect or drum of your own from a Faust program
  (no pitch; `gate` is a trigger). It is checked (sounds, ends within `length`, no DC, sane peak), rendered and
  added as a row of `kit:<kit>`; a failed check raises with the reason. Keyword arguments set its controls, so
  one program gives several rows (`sj.sound("boom-low", BOOM, length=1.5, tune=40)`). Starting programs:
  `get_guide("Making instruments")`, section "Sounds",
- `"custom:<id>"`, an instrument you made with `create_instrument`,
- what `sj.kit(...)`, `sj.sampler(...)` and `sj.slices(...)` return: your own WAVs as named rows (played as
  recorded), as pitched zones (`sj.sampler("brass", "out/brass-C4.wav", root="C4")`), or as cut pieces of one
  recording. Each file goes once into the shared library's store (FLAC) and the project names it
  (`store:<hash>.flac`): the project holds no copies and keeps playing after your work folder is gone. Prefer
  `start_s`/`len_s`/`gain_db`/`semitones` on one file over writing trimmed copies; downloads go in
  `library/downloads/<name>/` with a SOURCE.md, never in the work folder; prepare in a scratch folder,
  `save_sound` the result, then delete the scratch copies.
- `"lib:<name>"`, a sound from the shared library every project can play (strings, piano, kits, synths saved by
  other songs). **Search it first**: `print(sj.search("violins long"))` (or `kind="kit"`). A bare `lib:violins-long`
  is stored as `lib:violins-long@1`, so the song keeps that version when the library gets a newer one. To share
  a sound you made, `sj call save_sound '{"from": "kit:hits", "name": "punchy-hits", "tags": ["drums"]}'`. To
  download one, put it in the library's `downloads/<name>/` folder with a `SOURCE.md` (address, licence, date),
  never in your work folder; make a kit or sampler from it (`folder=`, `sfz=`) and `save_sound` it.
  `gather_sounds` copies the library sounds a song uses into its project, for sending it to someone.

## Sending, measuring, finishing

- `song.submit(note)` sends everything as **one draft**, one undo. The person keeps it whole or part by part.
  Run the script again after a change: it sends a new draft with only what differs. Nothing is kept until the person
  keeps it, unless they asked you to (`sj call keep_draft {}`).
- **The person's edits win.** `sj.open()` prints what they changed in the window since your last run (to stderr).
  When your script sends a part they edited as it was before their edit (the script was written before it), their
  version stays and the answer says "kept theirs"; everything else you wrote goes in. Put their edit into your
  script so the next run agrees. A new version of that part, written after you saw their edit, goes in. To put
  your old one back because they asked: `song.submit(note, over=["track:Kick/drop-1"])` (or `over=["all"]`).
  A part of your draft they left out when keeping is treated the same: re-running does not bring it back.
- `song.render()` returns SuperJam's numbers: loudness per section and per track, bands, clipping, a picture path.
  Fix the music by changing the script (a note, a level, a curve), not by processing the WAV.
- **Compare with a real record.** `song.reference("/abs/or/relative/song.mp3")` once, and every `song.render()`
  adds "Against '<name>', yours minus its": octave bands, loudness, punch (how far hits stand above the body) and
  movement (how much the loudness changes over the song). Without one, the band line compares with a smooth
  average curve, which most real records are not; do not chase that line hard. A good remix reference is the
  original song or a track in the style you were asked for.
- **Make it breathe.** Real records move: quiet parts are quiet so the big parts hit (movement 4 LU or more is
  common in dance music; under 2.5 sounds flat). Give repeated hits `t.feel(...)` and 2-4 recordings per
  hat or clap (`alt` in `sj.kit`), and vary sends and velocities between sections instead of one level for all.
- `song.export("/abs/path/song.wav", loudness=-9)` writes the finished WAV.
- `song.summary()` lists what the change holds; `song.change()` is the JSON itself (the `apply_song_change` format).
- **whole_song=True** means the script is the whole song. Sections, tracks and buses it does not name are removed
  (so the starter jam a new project opens with goes away), and each track it names is exactly what the script says.
  The band parts the window makes (drums, bass, guitar, keys, lead lanes) stay in sections the script keeps; clear
  them in the window or leave them out by giving your sections new names. With `whole_song=False` the script only
  adds and changes.
- Render WAVs: SuperJam keeps the last 3 automatic renders. To keep one for your own analysis, name it:
  `song.render(name="check-2")` keeps it (the answer gives its path, in SuperJam's cache folder; the last 5 named
  renders stay). Before writing your own analysis, try
  `sj call measure_tracks` (loudness per track and section, bands, what masks what).
- `sj call measure_tracks '{"by":"bar","section":["drop-1"],"tracks":["Kick","Sub"]}'`: loudness per bar per track, all of them together, and the low end (under 120 Hz) per bar.
- `sj call measure_tracks '{"bands":"low","section":"drop-1"}'`: the low end in 1/3 octaves (25-250 Hz) per track and
  which tracks fill the same band ("Kick and Sub both fill 40-63 Hz in drop-1").
- `song.render()` also says when the safety limiter squeezed your loudest section toward the others (contrast before
  and after the limiter) and how much to lower the master.

Errors come back as `superjam.SuperJamError` with SuperJam's own words; nothing is half applied.
