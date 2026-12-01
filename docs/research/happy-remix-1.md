# What the "Happy" remix agent did, and what it means for SuperJam

Source: the opencode session "Happy Remix 1" (ses_dd0e7394dffeyRuZ5GO6Kpjvbo, Opus, 30 Nov 2026), in
`/Users/lev/projects/happy!`. Research only: nothing here has been built yet.

## What happened

The person asked for a club remix of a pop song: long build-ups on the hook, faster than the original, a drop
with bass, siren and horns, then a second drop crazier than the first. They also asked for no default
instruments.

| Time | What the agent did |
|---|---|
| 19:54 | Loaded `superjam-foundations` and connected. The MCP was pointed at the demo project the window had open; the agent noticed and asked. |
| 20:03 | Read the guide topics Songs, Recordings and Making instruments. Installed demucs, torch and whisper in a venv. |
| 20:07 | Made the project `Happy Remix.sj` (it starts with the default 4-bar jam). |
| 20:07–20:34 | Separated stems, found tempo (159.865) and downbeats with its own grid search, read chords from chroma, and timed words with whisper. Tested SuperJam takes in a scratch project with clicks and sines. Wrote `dsp.py` (486 lines by the end) and `instruments.py` (434). |
| 20:34 | Wrote `build.py`, the whole remix as code (917 lines by the end). |
| 20:35–20:38 | Measured each section and lane with its own `analyze.py`, then fixed the levels and EQ in Python. Built three times. |
| 20:39 | `place.py` made 11 sections and placed 53 rendered clips as takes. All of them landed one bar late (`at_bar` counts from 0), so it placed them again. |
| 20:39–20:42 | Rendered the song in SuperJam three times. Added a master block, "Club Shine" (it passed); a gentle glue compressor failed the audibility check. Exported at about −10 LUFS. |
| 20:45 | Asked whether it sequenced in SuperJam, it answered: "Nothing was sequenced in SuperJam." |

Of about 40 minutes of work (20:03 to 20:43), SuperJam did about 4 at the end (20:39 to 20:43), plus the early
tests of how takes behave. It served as a container: section order and tempos, takes, mixer at 0 dB, one master
EQ, render numbers and export. Tool calls: 103 in total (72 shell, 10 MCP `execute`, 8 writes,
8 reads, 4 edits, 1 skill). Most SuperJam work ran through `sj call` in shell scripts, not the MCP.

### What `build.py` is

It's a score written as code, with the sounds and the mix in the same file:

- **Time:** `at(section, bar, beat)` and `st(section, bar, step)` turn musical positions into seconds. The
  section list, with bars and tempo, is at the top.
- **Events:** helpers like `house(sec, b0, b1)`, `dub_drums(...)`, `roll(...)` (a snare roll that speeds up),
  `hook(sec, bar, gain)`, `chop(...)` (a vocal slice at a pitch) and `horns(t, g)`. Loops over bars call them,
  e.g. "every 4 bars, then every 2, then every bar".
- **Sounds:** about 25 synthesised instruments, including kicks, claps, hats, risers, a siren, an air horn, a
  supersaw, FM piano, a reese, a wobble and impacts.
- **Things that change over time:** filter sweeps over 24 bars, gain ramps (`np.linspace(0.55, 0.95, 24)`),
  pitch that rises chop by chop, and a tape stop.
- **Routing:** reverb and delay sends, the bass and pads ducking under the kick and snare, mono lows.
- **Mix:** a gain per lane, EQ per lane, and a limiter on the vocal.

The quality came from that freedom (any sound, any event, any curve, any routing) plus a fast loop: change a
number, rebuild in about 30 s, measure, repeat.

### Why it left SuperJam (its own words and what it ran into)

1. **Drums:** there is one drum kit (Naked Drums, a recorded acoustic kit, hard-coded in `render/src/sources.rs`).
   There's no way to bring in its own drum sounds, and custom instruments must be pitched (checked at three pitches
   within 25 cents). Drums, risers, impacts and noise effects can't be instruments.
2. **Fixed tracks:** five take lanes, plus drums, bass and three note parts. It put the drums on the guitar lane,
   so every render warned "no drums".
3. **No change over time:** a block's slider has one value for the whole song. Build-ups need sweeps and ramps.
4. **No routing:** no sends, and no sidechain from one track to another.
5. **Clips are cut, not shaped:** a fade of about 5 ms on every take dulls kick hits, so it padded each file to work
   around it. Takes are cut at the section's end, so tails are lost, and they can't start before the section
   (pickups).
6. **Editing a song one call at a time is slow for code:** 53 takes meant 53 `sj call`s, twice, and the song went
   from version 3 to 119.
7. **The MCP follows the window:** one answer said the person had opened another project, so it switched to the CLI
   with `SJ_SESSION`.

What it did like: `render_song`'s per-section numbers matched its own analysis, and the pink-noise balance told
it what the master needed. The audibility check refused a gentle master glue, which is right for a person's
slider but wrong for mastering.

### Who made the song structure

The agent did, from the brief's ingredients. The person asked for long build-ups on the hook, two drops with the
second crazier, house length and a faster tempo. The agent chose everything else:

- the 11 sections and their lengths (24-bar builds, a 32-bar second drop)
- raising the pitch a semitone with the tempo, to 169.4 bpm
- the original's first 8 bars as the intro
- half-time dubstep against four-on-the-floor in the drops
- which bars of the source to reuse
- how the hook gets denser in the build: every 4 bars → 2 → 1 → half → stutter

## What it means

The agent didn't avoid SuperJam out of habit alone. For this song, SuperJam couldn't hold what it wanted to make.
Where SuperJam could hold it (order, tempo, takes, master EQ, measuring, export), the agent used it.

The middle layer the person wants already exists in `build.py`: **musical time → events → sounds → mix**. The
agent wrote it in Python because SuperJam has no place for it. The direction is to make SuperJam that middle
layer and let code feed both ends:

- **Code makes sounds and analysis** (synthesis, samples, stem separation, beat tracking): what Python is good at.
- **SuperJam holds the events, timing, arrangement, changes over time, routing and mix**: what the person edits.
- **Audio clips stay allowed**, but they keep their recipe (source, slice, pitch, stretch, reverse, fades), so they
  can be changed without rebuilding.

Rules in the skill can't do this on their own, because models default to the code they were trained on. The lever
is to make SuperJam **the thing their code writes into**. Code that writes notes and clips into SuperJam is no
harder to write than code that writes samples into a numpy buffer, and it gives the person editable music.

## Directions, in order

### 1. Any number of tracks

One song has tracks the person or agent adds and names. Each track has:

- a kind: notes, drums or audio
- an instrument or kit
- its own chain, level, pan and sends
- optionally, a sidechain source

The fixed lanes become the default tracks of a new song. The window gets "+ Track". Blocks can target any track,
plus buses and master. Today `NOTE_PARTS`, `TAKE_LANES`, `SOURCES` and `TARGETS` are constants used everywhere:
model, render, tools and UI. This is the biggest change, and most of the others depend on it.

### 2. Sounds from anywhere

- **A sampler instrument:** one-shots or multi-samples from WAV files, mapped to keys. The agent can synthesise
  them in Python, download them, or slice them from a recording.
- **Drum kits from any samples:** a key → sample map, with a bus per voice like the current kit.
- **Unpitched instruments:** let kits and effects skip the three-pitches check.

This alone would have let the agent keep every drum hit, horn stab and bass note as notes in SuperJam, while its
own `instruments.py` made the sounds.

### 3. Changes over time

- Curves on block sliders and options, and on track level and pan, with a value per section or a ramp over bars.
- Glide and pitch bend on notes.
- A tempo ramp (tape stop) as an event.

### 4. Clips with recipes, not baked audio

These are properties of a clip, re-rendered from the original file:

- start offset and length
- pitch and stretch
- reverse
- fades, including none
- gain envelope
- start before the section (pickup) and ring past its end (tail)

Also a "slices as notes" sampler: chop a file into slices and play them from a note track. That would have held
every vocal chop and stutter as editable events.

### 5. Writing whole songs from code

- **A song document the agent can read and write whole:** `get_song --json`, edit, then `put_song`. It's checked
  and saved as one version, so one undo.
- **Batches:** a list of operations applied together.
- **A small Python helper with the same shape as `build.py`:** `at(section, bar, beat)`, `track.note(...)`,
  `track.clip(...)` and `track.ramp(...)`. Its output is SuperJam's structure, not samples.

This is the lever that changes behaviour: the agent keeps writing the code it's best at. Also count bars the same
way everywhere (`at_bar` 0 vs bar 1 cost a full re-place).

### 6. Script instruments: the loose escape hatch

A track whose sound comes from a script in the project:

- **Input:** the track's notes and its parameters.
- **Output:** audio, rendered offline and cached per section.
- **What the person can do:** move notes in the window and get a re-render. The agent can still write a wobble bass
  or siren that only code can make.

The same could work for offline effects. Two things to work out first:

- **Trust:** a project from someone else would run code, so the person has to approve it.
- **Repeatability:** the script's Python packages have to be pinned.

### 7. Measuring on the agent's terms

`render_song` already gives most of it. Add:

- bands and stereo width per track per section
- where the loudest peaks are
- a comparison against a reference track (the agent compared its drop with the original's chorus)
- exporting stems

A "subtle" intent for master and bus blocks, so a gentle glue can pass.

### 8. Holding a remix's source as structure

The heavy machine learning (stems, beats, word times) can stay in Python. SuperJam should hold its results:

- stems as clips on tracks
- a tempo map with downbeats, so the source lines up with bars
- chords in the sections
- named markers for phrases (the hook, the chorus lines)

### 9. Steering

- **In `superjam-foundations`, a rule for where each thing goes:**
  - a hit or note at a time → a note in SuperJam
  - a sound → an instrument, sampler or kit
  - a piece of a recording → a clip with a recipe
  - baked audio → only when nothing else can hold it, and the script that made it is kept beside it
- **Pin a session for MCP use**, so the window can't switch the project under the agent.
- **One number per review:** how much of the final song is editable (notes and clips with recipes) and how much is
  baked audio.

## How to know it worked

Run the same remix brief again with a fresh agent after directions 1, 2 and 5 are in. Check:

- How much of the song is editable?
- Can the person move one kick or one horn stab in the window and hear the change, with no rebuild?
- How long did it take, and how many calls?
- Is the result as good as this one? It's the bar to match.
