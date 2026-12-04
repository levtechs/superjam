---
name: superjam-foundations
description: The base for making music with SuperJam as an agent. SuperJam holds a song as editable events (sections, any number of named tracks of notes, drum hits and audio clips, effects, sends, ducking and curves over time) and turns them into sound; agents write whole songs as Python scripts with the bundled `superjam` package (`sj run song.py`) or call its tools over MCP or `sj call`. Covers where work belongs (the music in SuperJam, only raw sounds and analysis in your own code), connecting, which project folder you are in, the draft-and-keep contract with the person, the tools by job, working from numbers and pictures since you cannot hear, and known traps. Use it before any SuperJam work (writing, remixing or arranging a song, sound design, effect blocks, guitar tone, mixing, exporting), and load it first from any more specific superjam-* skill.
---

# SuperJam foundations

SuperJam started as a jam app for one person with a guitar: they play ideas, the app keeps them and builds a band
around them. It now also holds songs of any shape: sections in an order, and **any number of named tracks**, each
holding notes, drum hits and audio clips per section, with its own sound, effects, sends, ducking and curves that
move any of those over time. SuperJam turns all of it into sound. The person opens every note, hit, clip and curve
in the window and changes it, or asks you to, **without anything being rendered again outside SuperJam**. That is
the point of putting the music in SuperJam instead of in a WAV you made.

You are the arranger, producer and engineer, and **you cannot hear**: every tool that makes sound answers with
numbers and a picture.

The manual is `sj guide` (topics below). It is kept up to date with the tools, so read the topic for your job
instead of guessing. This skill covers what the manual does not: how to get in, whose project you are touching,
the rules of working with the person, and where the traps are.

> **Before your first write, know whose project it is.** The MCP tools (`superjam_*`, `tools.superjam.*`) work on
> the project the person's SuperJam window has open. Unless your task is to change the person's song with them, do
> not write through them. Use `sj call` with `SJ_SESSION` set to a folder of your own (section 2). Check before
> your first change: `sj path`, or the first `get_state` / `get_song`. A song that already has sections you did
> not write means you are in someone's project. Stop. A test agent wrote 14 versions into the person's demo song
> this way.

## 1. Getting in

The same tools come three ways:

- **MCP**: `sj mcp [--session DIR] [--as NAME]`. In opencode, the `opencode-superjam` plugin registers it with
  no `--session`, so it always works on the window's open project. The tools show up as `superjam_<tool>` (in
  opencode Code Mode as `tools.superjam.<tool>`), and pictures arrive as images.
- **Command line**: `sj call TOOL '{json}'` prints the answer. Pictures are saved as PNG files and their paths
  printed: open them with your file reader, because they are half the answer. `sj call --json TOOL '{..}'` prints
  one object (`ok`, `text`, `data`, `pictures`). Other commands: `sj tools` (every tool with its argument
  schema), `sj guide [TOPIC]`, `sj path` (the project folder in use), `sj check` (is everything installed).
- **Song scripts**: `sj run song.py` runs a Python script that uses the bundled `superjam` package on the project
  (it sets `PYTHONPATH`, `SJ_SESSION` and `SJ_BIN`; `--python PY` picks your venv's Python). The package's manual
  is `README.md` in the folder `sj package` prints: read it before your first script. Section 3 says when to use it.
- **Python packages**: share one environment across songs, never a `.venv` in a song's folder (each is about
  0.5 GB). Use `~/Library/Application Support/superjam/venv` (make it once with `python3 -m venv` if it is missing,
  then add what you need with its `pip`); `~/.cache/sjremix/venv` already has demucs, torch and whisper.

`sj` on the PATH is `~/.local/bin/sj`, which runs the installed app's copy. Inside the repo
(`/Users/lev/code/superjam`), `cargo build -p sj` makes `target/debug/sj`.

## 2. Whose project you are touching

The project folder is chosen in this order: `--session DIR`, then `$SJ_SESSION`, then the project the SuperJam
window has open (`sj path` prints it). When the window switches projects, the next answer says so.

- **Working on the person's song with them**: use the open project (no `SJ_SESSION`). Their window plays your
  changes within a moment.
- **Anything else** (experiments, tests, demos, a song of your own, a production run nobody is listening to):
  point `SJ_SESSION` at a new folder of your own (it is created on the first call) and work through
  `sj call`, or copy a project folder and point at the copy. Set it on every command (`export SJ_SESSION=...`
  does not carry between separate shell calls in most agent harnesses). The first answer in a new folder says
  there is no song yet. Everything under `~/Library/Application Support/superjam/projects/` belongs to the person,
  the "Demo - ..." projects included.

For a song of your own in a work folder, make the project there: `SJ_SESSION="$PWD/My Song.sj"` (the folder name
ends in `.sj`, so the person can double-click it to open it in SuperJam). Put that on every `sj` command.

A project is a folder `Name.sj`: `state.json` (blocks, mix, loop), `song.json` and `song-<rev>.json.gz` (every
version, gzipped), `accepted-song.json` (what the person last kept), `ideas.json`, `takes/` (their recordings),
`blocks/`, `programs/`, `exports/`, `log.jsonl` (older projects also `sounds/`; other sound files live once in the
shared library's store and the song names them `store:<hash>.flac`). Renders and caches live outside it, in
`~/Library/Caches/SuperJam/`. Read these if you need to, but change things only through
tools. The window and other agents watch the folder, and a hand edit skips the checks and the undo history.

## 3. Where the work goes: the music in SuperJam, sounds anywhere

**If something can be a note, a hit, a clip, an effect, a send, a duck or a curve, put it in SuperJam.** Use your
own code (numpy, librosa, demucs, anything) for what SuperJam does not do: separating stems, finding the tempo,
chords and word times, analysing, and **making raw sounds** (one kick, one riser, one wobble note, a resampled
phrase) saved as WAV files. Then play those WAVs from SuperJam as kit rows, sampler zones, slices or audio clips.

Do **not** mix or sequence music into a WAV and drop it in as a clip when SuperJam could hold the events. A whole
drum lane rendered in numpy is one block the person cannot touch; the same drums as kit hits are 400 hits they can
move, mute or change the sound of. An earlier agent made an excellent remix entirely in numpy and placed 53 rendered
WAVs into SuperJam; the person could change nothing in it. That is what this section exists to prevent.

| You want | In SuperJam |
|---|---|
| Any sound at all (strings, piano, a kit, a synth another song made) | Search the shared library first: `search_sounds {words}` or `sj.search(...)`, then play it as `lib:<name>` (stored pinned, `lib:<name>@<v>`). Download new ones into the library's `downloads/<name>/` with a `SOURCE.md` (address, licence, date), never into your work folder, and `save_sound` what you build from them; `gather_sounds` copies a song's library sounds into its project |
| A drum pattern, fills, rolls that speed up | A track with a kit (`kit:club`, `kit:house`, your own WAVs via `sj.kit`, or a downloaded kit folder via `sj.kit(folder=...)`), `pattern()`, `hit()` in a loop over `grid()` |
| Risers, impacts, sirens, horns, sweeps, reverse cymbals | Rows of `kit:club`; the `noise` synth with `sound:cutoff`/`sound:highpass` ramps (a riser or sweep of any length, as one note); any synth with a `sound:pitch` ramp or lfo (a siren, a dive, a pitch riser); a one-shot you design yourself with `create_sound`; or your own WAV as a kit row or an audio clip |
| Vocal chops, a hook repeated and pitched up | `sj.slices()` on the separated vocal, then `hit()`; pitch with `semitones` per clip or a sampler |
| Bass, 808s, leads, supersaws, pads, plucks, piano, organ, brass | Built-in instruments and synths with controls you can curve (`sj call list_sounds '{}'`: `supersaw`, `reese`, `wobble`, `sub`, `808`, `pluck`, `pad`, `brass-stab`, `fm-piano`, `growl`, `noise`, ...; every synth and `custom:` instrument also has `sound:pitch` in semitones), `custom:<id>` from `create_instrument`, a downloaded SFZ or a folder of notes (`sj.sampler(sfz=...)`, `folder=`), or one note you rendered, played from `sj.sampler()` |
| A wobble, a filter opening over 8 bars, a volume build | Curves: `sound:<control>`, `fx:<block>.<option>`, `level`, `send:<bus>`; `.ramp()` for a build, `.lfo(start, end, every="1/8", shape, lo, hi)` for a wobble or tremolo in time with the beat (never bake a wobble into a WAV) |
| Sidechain pumping | `duck(by="Kick", ...)` |
| Reverb or delay throws | A bus with the effect and `send()` per track (or a `send:` curve) |
| A sample sped up, slowed, reversed, a tape stop | An audio clip with `semitones`, `bpm`, `reverse`, `speed=(1, 0)` |
| An effect no block has | `create_block` (a small Faust program, section 7); only as a last resort render it into a WAV, and say so with `made_by` |
| Effects (filter sweep, echo, hall, drive, width, limit, bitcrush, gate) and EQ (`lowcut`/`highcut` with 12/24/48 dB slopes, `bell`, `shelf`) | `sj.fx(...)` on a track, bus or the master; `sj call list_blocks '{}'` lists every block with its slider and options, which are also the curve names |
| A whole lineup of tracks to start from | `add_lineup` (band, club, jazz, hip-hop), or make each track yourself |
| The band lanes (drums, bass, guitar, keys, lead, voice) as named, editable tracks | `set_band_lane {lane, name}` renames a lane, `{lane, remove: true}` empties it everywhere; `band_to_track {lane, sections?, name?}` turns what it played into a free track (notes, hits, takes as audio clips) and empties the lane |
| Loudness for the club | `song.master(fx=[sj.fx("limit", ...)])` and `export(loudness=...)`, judged from `render()` numbers |
| Your own analysis of the mix (loudness per track, per bar, the low end, clashes) | `measure_tracks` (`by: "bar"` for loudness per bar, with a row for the whole low end under 120 Hz, `bands: "low"` for 25-250 Hz in thirds per track), and `render_song {stems: true}` for one WAV per track and bus if you must look closer |

The one place for a whole rendered WAV: a stretch that truly needs sample-level processing SuperJam cannot express.
Keep it as short as the effect needs, keep the notes around it as events, and tell the person which part is baked.

## 4. Writing a song as a script

For more than a few changes (a new song, a remix, a whole arrangement), write a script with the `superjam`
package and run it with `sj run`. It is the same timeline you would write in numpy, with events instead of samples:
`sj.at(section, bar, beat)` positions (bars and beats from 1), tracks with `note`, `hit`, `chord`, `pattern`,
`audio`, `fx`, `send`, `duck` and `curve(...).ramp(...)`. `song.submit()` sends it all as one draft;
`song.render()` returns the numbers to judge it by. Read `$(sj package)/superjam/README.md` first.

- Work in rounds: change the script, `sj run` it, read `render()`, fix. Each run sends only what changed.
- Fix the music in the script (a velocity, a level, a curve, a note), never by processing the exported WAV.
- Keep the script in the work folder next to the project; it keeps scripts and notes, not audio. Every sound file a
  clip, kit row or sampler names goes once into the shared library's store when applied (`store:<hash>.flac`;
  MP3, M4A, AIFF and CAF converted), so the project stands on its own without holding copies. Downloads go in
  `library/downloads/<name>/` with SOURCE.md; prepare in a scratch folder, `save_sound` the result, delete the
  scratch copies. Prefer `start_s`/`len_s`/`gain_db`/`semitones` over trimmed copies.
- Small edits later (the person asks to move one hit): use the single tools (`set_clip`, `set_track`,
  `set_curve`) or run the script again with the change. Never rebuild everything for one note.

## 5. The rules of working with the person

- **Everything you change is a draft.** A new or revised block plays at once but stays unkept, and a song change
  leaves the person's last kept version in place. They keep or reject it by listening. Call `accept`,
  `accept_song` or `accept_instrument` only when the person asks you to, or your task says so (for example a solo
  production run with nobody to listen).
- **Drafts are kept part by part.** `review_draft` shows the draft as a tree (song, sections, each track, each
  track's section and clip); `keep_draft` with `paths` keeps only those parts. The person usually does this in the
  window. Call `keep_draft` yourself only when told to.
- **The person's own edits win.** When they change something in the window (a hit, a clip, a level, a curve,
  a removed track), your next call first lists it ("Since you last saw the song ... the person changed:"). A
  change of yours made before you were told, or one that sends that part as it was before their edit (your
  script re-run unchanged), keeps theirs and says "kept theirs"; everything else you sent goes in. So re-running
  your script is safe. Read the list and build on their edit: fold it into your script so your next run agrees.
  A new idea of yours for that part, sent after you were told, is written. To put back your old version because
  they asked: `submit(note, over=["track:Kick/drop-1"])` in the package, or `over` on `apply_song_change`.
  A part of your draft they **left out** when keeping counts the same way: your unchanged re-run does not bring
  it back. The person sees which of their edits stayed on the draft card.
- **Going back**: `undo_song` steps the song back one version, `reject_song` returns to the kept version,
  `reject` takes back a block draft. Undo never deletes the WAVs in `takes/`.
- **Never make sound and never open the microphone.** No `afplay`, no opening audio files. Use `transport` only
  when the person asks you to press Play, because it plays on their speakers.
- **Several agents on one project**: pass `as` with a short name of your own in every call. Each name is then
  told what the person and the other names changed since its last call. Without `as`, every agent is "agent" and
  none of them sees the others.
- **Talk like a guitarist, not an engineer.** The person has never used a recording program. When you write to
  them, leave out Hz, dB, ms, LUFS, bus, sidechain, tool names and ids. Say what changed and what to listen for in
  two or three sentences, for example: "The chorus drums now open up on the ride cymbal. Listen for the lift at
  0:42."
- **Passing the checks means safe and pointed the right way, not good.** Say so. The person's ears decide.

## 6. First moves, every time

1. `get_state`: the loop, every chain and block, drafts, and what others changed since you last looked.
2. `get_song`: facts, order, every section's chords and parts. Add `section` and `grid: true` to get a sixteenth
   grid of one section, which shows whether a riff sits with the kick.
3. Before you call a tool for the first time, read its argument names: `sj tools NAME` (any part of the name works: `sj tools curve`). These names
   are easy to guess wrong: `find_grooves` takes `words`, and `set_mix` takes `level_db`.
4. Read the guide topic for your job, once and properly. Before writing parts, also call `get_song_options` for
   the instruments, comping patterns, bass styles and drum edits.

## 7. Jobs, guide topics and tools

| Job | `sj guide` topic | Tools |
|---|---|---|
| Any tracks: notes, hits, audio clips, effects, sends, ducking, curves | `README.md` of the package (`sj package`), guide topic Tracks | `sj run`, `get_tracks`, `apply_song_change`, `add_track`, `set_track`, `remove_track`, `add_lineup`, `set_band_lane`, `band_to_track`, `set_clip`, `remove_clip`, `set_curve`, `add_bus`, `set_bus` (`master` too), `remove_bus`, `add_kit`, `add_sampler`, `list_sounds`, `list_blocks`, `review_draft`, `keep_draft` |
| A one-shot sound of your own (a drum, a zap, a riser) | Making instruments ("Sounds") | `create_sound` |
| Measure the tracks: loudness, bands, width, clashes | Tracks | `measure_tracks`, `render_song` (`stems: true`), `export_song_wav` (`track` for one stem) |
| The band lanes (drums, bass, guitar, keys, lead: grooves, comping, bass styles) | Songs | `set_song`, `set_section` (`copy_from`), `find_grooves`, `set_drums`, `set_bass`, `set_part`, `remove_from_song`, `set_tempo`, `set_key`, `render_song`, `undo_song` |
| Turn the person's recording into a song | Recordings | `read_recording`, `keep_phrase`, `bass_from_take`, `set_take` |
| An effect (a "block": one small Faust program, one slider) | Workflow, then Contract, Manifest, Checks, Measurements, Faust essentials, Words to signal | `search_library`, `get_faust_doc`, `create_block`, `revise_block`, `render_and_measure`, `probe_block`, `set_slider`, `set_option`, `move_block`, `remove_block` |
| Guitar tone like a record | Guitar tone | `describe_tone`, `match_tone` |
| A new instrument sound | Making instruments | `list_instruments`, `create_instrument`, `revise_instrument`, `audition_instrument` |
| Mix and export | Songs ("Reading the render", "Levels") | `set_mix`, `render_song`, `export_song_wav`, `export_wav` |
| Check notes without audio | Songs | `get_song` with `grid`, `get_song_events` (use `--json` on the command line) |
| Hand a part to the person to play | Songs | `part_for_playing` |
| The practice loop, when there is no song | Workflow | `set_loop`, `set_song_loop` (makes one song section the loop that blocks are checked on) |

## 8. Working without ears

Work in rounds: change, render, read, fix. The first `render_song` of a big song makes everything (tens of
seconds for 30 tracks); after that SuperJam keeps each track's sound in its cache folder
(`~/Library/Caches/SuperJam`) and makes only what changed, so the next render takes a few seconds, even from a new
`sj` process. It returns the loudness of each section, each part's level, a Tracks block (each track's peak and
loudness per section), the balance against a smooth average curve, warnings, the WAV path and a picture.

**Aim at a real record, not the average curve.** Pass `reference` (an absolute path to an MP3, WAV, FLAC...; in a
song script `song.reference(path)` once) and every render adds "Against '<name>', yours minus its": octave bands,
loudness, punch and movement (how much the loudness changes over the song). For a remix the original is a good
reference; otherwise a released track in the asked style. The average-curve line alone misleads: real records are
not flat, and chasing it with master EQ makes a mix dull and boomy. Watch movement: quiet parts quiet so the big
parts hit (dance music often moves 4 LU or more; under 2.5 sounds flat). Repeated hits pasted at one velocity
sound programmed: give hats, claps and played parts `feel` (song scripts: `t.feel(vary=0.1, loose=3)`) and 2-4
recordings per hat or clap (`alt`). When the master's safety limiter eats the
difference between sections, a Contrast line says how much and how far to lower the master. `measure_tracks` goes
further per track: bands, width, crest and which tracks fight in the same band; `by: "bar"` gives loudness per bar
and `bands: "low"` shows which tracks share the low end. Open the picture (on the command line, read the PNG path it prints). It is a spectrogram with the section borders, one lane per part showing where it actually
plays, and a loudness bar per section. Look at the picture every round: the lanes catch parts that play where
they should not, or do not play where they should. The guide's "Reading the render" says what the numbers
should look like (for example, choruses louder than verses, a steady low end, some width).

For one block, `render_and_measure` compares it off and on at matched loudness, and `probe_block` runs it on
test signals. When an answer ends with "Next:", that is the tool's suggestion for the next step; follow it
unless you have a reason not to.

## 9. Traps (checked against the current build, 2026-12-03)

- **One render at a time on this Mac.** A long song's render uses 1.5-2 GB; renders, exports and `measure_tracks`
  wait for each other (a machine-wide lock says who is rendering), and `sj` stops itself with a clear message if it
  passes a third of the Mac's memory. Never start renders in parallel or in a background `&` loop, and never
  compare two builds by rendering both at once.
- **A `kit:naked-drums` track has six microphones** (kick, snare, hats, toms, overheads, room): set their balance
  with the track's `mics` (`{"room": -6}`), not with velocities. `band_to_track` copies the band mixer's drum
  levels there.
- **A relative `path` in `export_song_wav` or `export_wav` is relative to the project folder**, not to your
  working folder. Give an absolute path.
- **Blocks go on the track or group you want to change**: `create_block` with `target` set to the track's name
  ("Piano"), a bus or `master`, not a band lane like `keys` (in a song of free tracks those play nothing and the
  call is refused). The block is checked on that track's own sound and lands in its `fx` as a draft.
- **Band-lane blocks are checked on what is playing now**: the practice loop, or the song section `set_song_loop`
  picked. If the block's part is silent there, the check refuses or uses a stand-in. Point the loop at a section
  where that part plays first.
- **`level_db` on `set_drums`, `set_bass` and `set_part` sets this section's level** for that part; `set_mix`
  sets the part's level for the whole song. `vel` is how hard the part is played and changes the tone more than
  the level.
- **A new section starts empty.** `set_section` gives it chords and bars. Each section then needs its own
  `set_drums`, `set_bass` and `set_part` calls (or `copy_from` an existing section).
- **`intensity` and `vel` hardly change loudness.** To make a chorus louder than the verse, use `level_db` per
  section, then check each section's loudness in `render_song`. The guide's target is a chorus 2 to 4 LU above
  the verse.
- **Grooves come from `find_grooves`** (ids like `drummer3/session1/24`). Pick one within about 10 bpm of the
  section's tempo.
- **`export_song_wav` brings the song up to -16 LUFS** unless you pass `loudness` (a club master is around -9
  to -10), so the exported file is louder than the render's numbers. A ringing ending adds a few seconds after the last bar.
- **Command-line JSON**: put the whole argument in single quotes. For Faust code or anything long, build the
  JSON in a file with a script and pass `"$(cat args.json)"`. Hand-escaping quotes inside Faust code is where
  calls break.
- **`find_grooves` names the words it did not understand.** Rephrase with a style, a tempo and a feel
  (`'rock 120 driving'`, `'half time ballad 70'`).
- **Most answers end with "Song draft pending ... The human decides"**. That is normal; it is not a request to
  `accept_song`.
- **Positions in the package count from 1** (`sj.at("drop-1", 1, 1)` is the first beat), like the person counts.
  The single tools' `at_bar` on `set_take` counts from 0. Clips play to their end even past their section.
- **Renders are big** (about 30 MB for a 2-minute WAV). Renders go to a cache folder outside the project, which keeps the
  last 3 automatic renders and the last 5 named ones (`song.render(name="check-2")`), so a path from an older
  `render_song` may be gone. The answer gives the full path. To keep a file for good, export it.
- **`sj.open(whole_song=True)` makes the script the whole song**: sections, tracks and buses it does not name are
  removed, including the starter jam a new project opens with. With `False` the script only adds and changes.
- **Measure in SuperJam before writing your own analysis.** `measure_tracks` gives loudness per track and section,
  per bar (`by: "bar"`, which also gives the low end of all tracks together per bar), the low end per track (`bands: "low"`), width and what masks what. Write numpy analysis only for what it cannot tell you, and say what was missing
  in your report: that is how SuperJam learns.
- **High-pass with `lowcut`, not `filter`.** `sj.fx("lowcut", 1, freq=40, slope=2)` is a clean 48 dB/octave cut;
  `filter` is for sweeps and has resonance.
- **Two-way blocks** (weight, tilt, bell, shelf: `lighter..heavier`) take sliders from -1 to 1; the others 0 to 1.
  Choice options (filter `mode`, slopes) take the choice's number (0, 1, 2); `list_sounds` shows them.
- **Tempo, bars, meter and chords belong to sections** (`song.section("drop", tempo=170)`), not to the song.
- **Use one `as` name everywhere**: the MCP calls' `as`, `sj call ... '{"as": ...}'` and `sj run --as NAME`. A script
  run without `--as` writes as "agent", and your next call then reports that 'agent' changed the song.
- **A curve only lives in its sections.** Where a section has no curve for a param, the track goes back to its own
  setting; you never need reset points at the start of the next section. A `set()` holds to the end of its own
  section only.
- **A `level` curve is dB from the track's own level**, not the level itself: -3 on a track at -6 plays at -9.
  render_song says where each one ends up. Songs from before 2026-12-04 are converted when read and sound the same.
- **Try a script without saving**: `sj run --dry song.py` checks everything and saves nothing.
- **Exports hold the true peak under -1 dBTP** (between samples too, so MP3 encoding does not clip). A master
  `limit` block's ceiling is a sample peak; the export's limiter does the last decibel.

## 10. Reporting

To the person: plain words, as in section 3. To whoever gave you the task: also list every tool that was
confusing, missing, slow or wrong, each with the call that showed it. The owner fixes tools from those lists.

Skills built on this one (for example a sound-engineer, an arranger or a remix skill) assume everything here and
only add their own job.
