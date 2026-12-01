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

song = sj.open(whole_song=True)            # whole_song: the script describes the whole song; leave False to add to it
song.set(title="Happy (Club)", key="F# major", style="club")
song.section("build-1", bars=8, tempo=169.37, chords="F#m | D | C#m | C#m")
song.section("drop-1", bars=16, tempo=169.37, chords="F#m | D | C#m | C#m")
song.order = ["build-1", "drop-1"]

hits = sj.kit("hits", kick="out/kick.wav", clap={"file": "out/clap.wav", "gain_db": -2})   # your own WAVs
chops = sj.slices("hook", "stems/vocals.wav", [(12.30, 12.71, "hap"), (12.71, 13.05, "py")])
song.bus("Verb", fx=[sj.fx("room", 0.6)])

kick = song.track("Kick", sound="kit:club", role="drums")
kick.pattern("drop-1", "x... x... x... x...", "kick", vel=115)

clap = song.track("Clap", sound=hits).send("Verb", -12)
clap.pattern("drop-1", "....x.......x...", "clap")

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

print(song.submit(note="build and first drop"))        # one draft the person can keep, part by part
print(song.render())                                   # measure it: loudness, bands, clipping, per section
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
number. `role` (drums, bass, chords, lead, vocal, fx) only helps the checks and the window's colours.

| Call | Puts in |
|---|---|
| `t.note(pos, key, len, vel, glide=)` | One note. `key`: `"C#4"`, MIDI number, or a kit row name |
| `t.hit(pos, row, vel)` | One hit of a kit row or slice (`"kick"`, `"hap"`) |
| `t.chord(pos, "Am7", len, vel, octave, strum="1/64")` | The chord's notes, optionally strummed |
| `t.notes(section, "1.1 C4 1/4 90, 1.2.5 E4 1/8 80")` | Notes as text: bar.beat[.sixteenth] key length velocity |
| `t.pattern(section, "x..x ..x.", row, step="1/16", vel, accent, bars=[...])` | A repeating step pattern |
| `t.audio(pos, file, start, length, gain_db, fade_in, fade_out, semitones, bpm, reverse, speed=(a, b), loop_bars)` | A piece of a recording |
| `t.fx(block, slider, **options)`, `t.send(bus, db)`, `t.duck(by=track, depth, release)` | Effects, sends, ducking |
| `t.curve(param).set(pos, v)` / `.ramp(start, end, from, to, "lin"|"exp")` | Change over time |
| `t.clear(section)` | Empty the track in that section (before writing it again) |

Notes go into one clip per section (`clip="main"`). Pass another `clip=` name to keep layers apart, and
`t.clip_sound(section, clip, sound)` to play that layer with another sound.

**Curve params:** `level`, `pan`, `send:<bus>`, `fx:<block>` (its slider), `fx:<block>.<option>`,
`sound:<control>` (a control of a synth, e.g. `sound:cutoff`). A ramp across sections is split for you.

## Sounds

`sound=` takes:
- a built-in instrument or synth (`sj call list_sounds {}` lists them all, with their rows and controls),
- `"kit:club"` and other built-in kits (rows: kick, clap, snare, hat, open-hat, crash, impact, riser-4s, siren …),
- `"custom:<id>"`, an instrument you made with `create_instrument`,
- what `sj.kit(...)`, `sj.sampler(...)` and `sj.slices(...)` return: your own WAVs as named rows (played as
  recorded), as pitched zones (`sj.sampler("brass", "out/brass-C4.wav", root="C4")`), or as cut pieces of one
  recording. Files are copied into the project, so the person keeps them.

## Sending, measuring, finishing

- `song.submit(note)` sends everything as **one draft**, one undo. The person keeps it whole or part by part.
  Run the script again after a change: it sends a new draft with only what differs. Nothing is kept until the person
  keeps it, unless they asked you to (`sj call keep_draft {}`).
- `song.render()` returns SuperJam's numbers: loudness per section and per track, bands, clipping, a picture path.
  Fix the music by changing the script (a note, a level, a curve), not by processing the WAV.
- `song.export("/abs/path/song.wav", loudness=-9)` writes the finished WAV.
- `song.summary()` lists what the change holds; `song.change()` is the JSON itself (the `apply_song_change` format).

Errors come back as `superjam.SuperJamError` with SuperJam's own words; nothing is half applied.
