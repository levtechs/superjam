# Brief: make the default sound balanced, then re-render the three songs

You work in `/Users/lev/code/superjam` (Rust workspace, nothing is committed; do not commit). The owner is asleep:
no sound may be played, no permission prompts, nothing outside this repo and
`~/Library/Application Support/superjam/`. Stop by **05:45** local time (check `date`), with a report.

## Why

`docs/listening-check.md` measured the three songs agents wrote tonight (`~/Library/Application Support/superjam/songs/{rise,funk,bossa}`).
Read it first, the whole file. The measured faults:

1. **The bass has no bottom.** It is the sampled Growlybass (`crates/inst/src/bass.rs`). Its strongest band is
   150-330 Hz; the 40-80 Hz octave is 14-18 dB below that; in `rise` the bass sits 7-13 dB under the kick below 120 Hz.
2. **Every mix is boxy and dull**: 250-500 Hz is 5-8 dB over a pink-noise slope and 8 kHz is 9-26 dB under it.
3. **Exports differ in loudness** (funk is 3 LU under rise) and the delivered `out/song.wav` files are stale
   (older engine builds).
4. Section joins in `rise` jump by about 5 LU (probably meant; leave the arrangement alone).

The owner wants songs that sound like a band recorded in a studio. The built-in instruments are the starting point
of every song, before any agent-made block, so they must be balanced as they come.

## What to do, in this order

1. **Bass with a real fundamental.** In `crates/inst` make the default bass full: for example a clean low layer
   that follows each note's pitch and envelope (a sine or soft triangle at the fundamental, shaped like the note,
   fading with it), mixed under the samples, plus a gentle cut where the samples are nasal (650-1300 Hz) if
   measurements say so. Look first whether the Growlybass folder
   (`~/Library/Application Support/superjam/instruments/growlybass`) has a cleaner or DI variant that already has
   the fundamental; use the best source. Target, measured on a rendered bass line with notes E1 to G2: the
   40-120 Hz band within about 3 dB of the 120-300 Hz band; no pitch error; no click at note starts or ends;
   notes still sound like a played electric bass (keep pick attack and the samples' character on top).
   Keep `inst::load("bass")` and the `Instrument` trait as they are; other crates depend on them.
2. **Guitar, keys, organ, lead, acoustic, voice** (`crates/inst/src/*.rs`): measure each alone (a chord pattern
   and a melody). Where one is boxy or dull against a reasonable target for that instrument, fix it at the
   source (the synthesis or sample choice), not with a master EQ. Do not make everything bright: a bass and a
   rhodes are dark by nature.
3. **Default balance of a song** (`crates/song/src/render.rs`, default part levels, drum bus levels in
   `crates/render/src/sources.rs` `default_gain_db` if that is where they live): with no blocks and no level
   changes, a rock section with drums, bass, guitar and keys should measure, in octave bands against a pink
   slope, within about ±4 dB from 63 Hz to 4 kHz and no more than about 8 dB under at 8 kHz; kick and bass about
   level below 120 Hz; cymbals and hi-hat audible (the kit's overheads carry the air). Use the kit's microphones
   well (`crates/render/src/sources.rs` lists the buses) before any EQ.
4. **`render_song` and `export_song_wav`** (`crates/sj/src/song_tools.rs`): add to the text and the data
   (a) octave-band balance against pink for the whole song with one plain line when a band is more than 6 dB
   off ("boxy", "short of deep bass", "dull"), (b) "bass under the kick by N dB below 120 Hz" when above 6 dB,
   (c) loudness per section and a line when a join jumps more than 4 LU. `export_song_wav` gets an optional
   `loudness` (LUFS, default −16 for the whole song, peak kept under −1 dBFS; `"loudness": "as is"` turns it off)
   and says what it did. Add fields only; the opencode plugin reads the existing ones.
5. **Tests**: add tests next to the code for the measurable targets in 1 and 3 (they must be deterministic).
   `cargo test -p inst -p song -p sj -p render` must pass, and `cargo build -p app` must still build. Do not
   edit `app/`, `crates/tone`, `crates/sj/src/tone_tools.rs`, `crates/pedal`, `crates/jam`, `crates/capture`,
   `crates/analyze`, `crates/band`, `opencode-superjam/`, `docs/video/`. Another worker is adding
   `crates/tone` and edits `crates/sj/src/{lib,tools,guide}.rs` and the `Cargo.toml` files: re-read those
   before any edit of yours and keep edits there minimal. If the workspace briefly does not build because of
   its half-written files, wait a minute and retry.
6. **Re-render the three songs with the new build**, without changing what they play:
   copy each `songs/<name>/session` to `songs/<name>/session-v2` and work on the copy only (use
   `./target/debug/sj call <tool> '<json>' ` with `SJ_SESSION=<copy>`; never touch the original `session` or
   `out` folders). Then act as the mix engineer through the tools only: use `render_song` and
   `render_and_measure`, part levels (`level_db`), mixer levels and, where needed, blocks, until the song meets
   the targets in 3 and the bass/kick balance. Do not change sections, chords, notes, tempo or length.
   Export to `songs/<name>/out2/song.wav` at −16 LUFS.
   For **rise** also remake the five stage files in `out2/` with the same names and the same lengths as in
   `out/` (`stage1-riff.wav` … `stage5-final.wav`; `out/notes.md`, section "Stage exports", says how each was
   made). A film is cut to them, so the timing must not change by a sample: check the lengths.
7. **Report** in `docs/sound-quality.md`: before and after numbers per song (octave bands against pink, bass
   against kick below 120 Hz, LUFS), what changed in each instrument and why, what you could not fix, and what a
   person should listen for. Plain words, short. Say clearly that nobody has listened.

## How to measure

`tools/exp/listen.py` (`prep`, `measure`) holds the measuring code used for the listening check; reuse it or
the Rust measurements in `crates/render/src/measure.rs` (`measures`, `spectrum`, `lufs`). Rendering one stem
alone: `sj call export_song_wav` with mutes, or call `inst::load(..).render(..)` from a small example in
`crates/inst/examples/`. A bass line and a kick can be compared band by band below 120 Hz.

## Reporting

When you are half-way and when you are done, tell the lead in one or two sentences:
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`. Say what is measured and what is not.
Do the work yourself; do not hand the whole task to another agent.
