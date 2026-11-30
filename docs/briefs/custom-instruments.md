# Custom instruments made from a description

## Why
The owner wants instruments of his own, made from words the way effect blocks are ("a warm, breathy pad",
"an 80s brass stab", "a muted funk guitar"): the agent writes the sound, he hears it, keeps or discards it,
and picks it in a part's Sound picker like any built-in instrument. Today `inst::load(name)` only knows a
fixed list (`crates/inst/src/lib.rs`, `LIST`).

## What to build
1. **A Faust instrument** in `crates/inst` (new `crates/inst/src/faust.rs`): loads a compiled Faust program
   with the usual instrument controls `freq` (Hz), `gain` (0..1) and `gate` (0/1), and plays notes as
   voices (one instance per sounding note, a free-voice pool, voice stealing past 16). Offline render only
   (`Instrument::render`), with the note's release tail (stop a voice when its output stays under -80 dB for
   50 ms after the gate drops, cap 4 s). Reuse `pedal::host` (`DspModule`, `Dsp`) and `pedal::faust::compile`
   for compiling; see `crates/pedal/src/{faust,host}.rs` and how `crates/sj/src/tools.rs` builds blocks
   (`build`, checks, versions in `blocks/<id>/v<N>/`).
2. **Where they live**: per project, `<project>/instruments/<id>/v<N>/` with `instrument.dsp`, `.wasm`,
   `.json` and `manifest.json` (`id`, `name`, `description`, `range` [lo, hi], `by`, `accepted`). The song
   names one as `"custom:<id>"` in `NotePart.instrument`. `inst::load("custom:<id>")` must find it: add a
   project folder setter (e.g. `inst::set_project(dir)`, a process-wide `RwLock<Option<PathBuf>>`) that
   `sj` and the app's builder call when they open a project (`crates/sj/src/ctx.rs`, and tell me the one line
   for `app/src/builder.rs`; do not edit `app/`). `inst::list_for(project)` returns the built-in list plus
   the project's accepted custom ones as ("custom:<id>", name + description).
3. **Tools** in a new `crates/sj/src/inst_tools.rs`, wired into `tools.rs` like `song_tools`:
   - `create_instrument {name, description, code, range?}`: compile, then **checks** before it is kept:
     compiles; makes sound at three pitches across its range; pitch within 25 cents of the asked note
     (measure the fundamental); no NaN, no clipping above -0.5 dBFS at gain 1 for a 4-note chord; release
     ends within 4 s; CPU under 2% of real time per voice. Failing checks answer with plain reasons and do
     not keep it. A passing one is a **draft** (like blocks) that the person keeps or discards.
   - `revise_instrument {id, code?, name?, description?}`, `accept_instrument {id}`, `reject_instrument {id}`,
     `list_instruments`, `audition_instrument {id, notes?}` (renders a short phrase to a WAV in the
     project's `renders/` and returns its path plus measurements and a spectrogram picture, like
     `render_and_measure`).
   - `set_part` must accept `"custom:<id>"` (see the instrument check in `crates/sj/src/song_tools.rs`
     around `inst::load(&i).is_err()`).
4. **Guide**: a "Making instruments" topic in `crates/sj/guide/` with the contract (controls `freq`, `gain`,
   `gate`; mono or stereo out; no input), two or three vetted starting programs (a subtractive synth voice
   with an envelope, a plucked string, an FM electric piano or brass), and the words-to-signal advice from
   the blocks guide.
5. **Tests**: `crates/inst/tests/custom.rs` (pitch, voices, release, determinism) and an `sj` test that
   creates, accepts and plays one in a song (`render_song` with a part using it).

## Rules
- Own: `crates/inst/src/faust.rs`, small additive edits in `crates/inst/src/lib.rs` and `Cargo.toml`,
  `crates/sj/src/inst_tools.rs`, minimal wiring in `crates/sj/src/{lib,tools,ctx}.rs`, `crates/sj/guide/`,
  minimal edits in `crates/song/src/render.rs` only if `inst::load` needs the project. Do not edit `app/`.
- Keep disk use small (about 6 GB free; the target folder is shared with other builds); no release builds.
- No commits. Never play sound.
- Hand in `docs/custom-instruments.md` (what exists, check results, what is not done) and tell me with
  `--tell`: what works, the one line I must add in `app/src/builder.rs`, and the exact data shape of
  `list_instruments` so I can show them in the Sound picker.
