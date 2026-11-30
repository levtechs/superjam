# Custom instruments made from a description

Brief: `docs/briefs/custom-instruments.md`. Nothing here has been heard: all of it is measured offline, and no
sound was played.

## What exists

- **`crates/inst/src/faust.rs`**: `Custom` plays a compiled Faust program as an instrument.
  - It needs the controls `freq` and `gate`; `gain` is optional and its absence is warned about. It refuses
    programs with inputs, or with 0 or more than 2 outputs. One output is centred; two are stereo.
  - One `pedal::Dsp` per sounding note, from a pool of free voices that grows on demand up to 16.
    - The same key played again strikes its own voice again.
    - Past 16, it takes the voice released longest ago, else the oldest. A taken voice gets a one-sample
      gate-low so its envelope restarts.
  - Offline render only (`Instrument::render`), with the release tail. A voice stops when its output stays
    under -80 dB (1e-4) for 50 ms after the gate drops, and is cut 4 s after release.
  - Invalid samples (NaN, inf) are zeroed and counted. A trap in the program silences that render and is
    reported.
  - A little human spread: ±2 ms on timing and ±4% on strength, seeded, so renders are deterministic.
    Checks render without it.
  - `render_with(..) -> (Stem, Stats)` gives the stats the checks use.
  - `fundamental()` (YIN with parabolic refinement) and `cents()` are public.
  - The compiled module is cached by version folder plus the wasm's size and modification time.
- **Where they live**: `<project>/instruments/<id>/v<N>/` holds `instrument.dsp`, `.wasm`, `.json` and
  `manifest.json` (`id`, `name`, `description`, `range` [lo, hi] as MIDI numbers, `by`, `accepted`). The
  highest version is what plays.
- **`crates/inst/src/lib.rs`** (additive changes):
  - `inst::set_project(Option<PathBuf>)` and `inst::project()`: a process-wide `RwLock`.
  - `inst::load("custom:<id>")` looks the instrument up in that project.
  - `inst::list_for(project)` returns the built-ins plus each kept custom instrument as
    `("custom:<id>", "<name>: <description>")`. A draft revision of a kept instrument still lists under its
    kept name.
  - `inst::cache_key(name)` is `name` for built-ins. For custom ones it is
    `custom:<id>@<project>/v<N>/<wasm stamp>`.
- **`crates/song/src/render.rs`**: two small edits.
  - The instrument cache is keyed by `inst::cache_key`.
  - The stem-cache hash uses `inst::cache_key`.
  - Together, a revised or discarded version is never served stale from either cache.
- **`crates/sj/src/ctx.rs`**: `Ctx::new` calls `inst::set_project(Some(session.dir))`. The window's
  builder, `drums.rs` and `sj` all create their `Ctx` that way, so the app needs no change. Each instrument
  tool also sets the project.
- **`crates/sj/src/inst_tools.rs`**, wired into `tools.rs` like the other tool modules:
  - `create_instrument {name, description?, code, range?}`. `range` takes `[36, 84]` or `["C2","C6"]`
    (default C2 to C6, at least an octave). The id is a slug of the name, with `-2`, `-3` and so on added
    when taken.
  - `revise_instrument {id, code?, name?, description?, range?}` makes version N+1. A failed revision leaves
    the current version alone.
  - `accept_instrument {id}` keeps the newest version.
  - `reject_instrument {id}`:
    - A revised instrument goes back to its last kept version.
    - One that was never kept is removed, and the answer names the song sections that still use it.
    - A kept one with no draft is an error.
  - `list_instruments`: the shape is below.
  - `audition_instrument {id, notes?}`:
    - `notes` are steps like `"C3 E3+G3 C4"`, half a second each, the last one held 1.5 s. The default
      phrase crosses the range at varied strengths and ends on a 4-note chord.
    - It writes `renders/instrument-<id>.wav`.
    - It returns `measures` (peak, LUFS, centroid, attack, sustain, width and the rest), the pitch error of
      each single note in cents, voice counts and the release time.
    - It returns one picture: plain sine tones of the same notes against the instrument, at matched
      loudness (`render::picture::compare_png`).
  - A version made by `human` is kept at once. Any other is a draft (`accepted: false`), as with blocks.
- **`set_part`** accepts `"custom:<id>"`. An unknown one is refused with the list of the project's
  instruments.
- **The guide**: a new topic, `get_guide("Making instruments")`, in `crates/sj/guide/guide.md`. It covers
  the contract, the tools, the checks with level targets and a workflow. It has three starting programs:
  - a subtractive synth (two detuned saws and an envelope-driven lowpass);
  - a Karplus-Strong plucked string, damped on release;
  - an FM electric piano with a tine partial.

  It ends with words-to-sound advice and licence notes.

## The checks (`create_instrument` and `revise_instrument`)

A failure answers with plain reasons and the numbers, and the version folder is removed.

1. It compiles and loads, has `freq` and `gate`, and has no input.
2. Three single notes at 15%, 50% and 85% of the range, at full strength, held 1 s:
   - Each must be louder than -60 dBFS RMS.
   - Each must have a measurable fundamental within 25 cents of the note asked for.
3. A 4-note major chord with the octave on the middle note, at full strength: the peak must be at most
   -0.5 dBFS. A peak under -30 dBFS only gets a "quiet" warning.
4. No invalid samples and no crash in any of the above.
5. Every note falls silent within 4 s of release.
6. One two-second voice, best of two runs: under 2% of real time.

Warnings that do not block: no `gain` control, a GPL library function, a very quiet output.

Results for the guide's programs, from `guide_programs_pass_the_checks`, debug profile (which is optimized
here):

| program  | pitch error (G2, C4, F5) | chord peak | ring after release | CPU per voice |
|----------|--------------------------|------------|--------------------|---------------|
| synth    | +3.4, +3.5, +3.5 cents   | -3.3 dBFS  | 0.30 s             | 0.25%         |
| pluck    | 0.0, 0.0, +0.1           | -1.8 dBFS  | 0.56 s             | 0.09%         |
| FM piano | -0.1, -0.1, +0.1         | -2.5 dBFS  | 0.34 s             | 0.61%         |

The synth's +3.5 cents is real: two saws at ×1 and ×1.004 average out to that.

Refusals the tests confirm:
- ×1.5 output: "peaks at +..";
- an octave up: "cents from the asked";
- a drone that ignores the gate: "still sounds 4 s after";
- a syntax error: "does not compile".

## Tests

- `crates/inst/tests/custom.rs` (4 tests): pitch across the range for all three programs; 16-voice polyphony
  and stealing; the release tail and the 4 s cut; deterministic renders; lookup by `custom:<id>` through
  `set_project`.
- `crates/sj/tests/instruments.rs` (2 tests):
  - The life cycle: the four refusals; create (a draft, not in `list_for`); audition (a WAV and a
    picture); accept (in `list_for`).
  - Then a song with a keys part on `custom:soft-saw` and everything else muted. `render_song` gives a keys
    level of -41 dB and a peak of -25 dBFS, so the part sounds.
  - Then revise to v2 (the cache key moves to `/v2/`), reject back to v1, and remove a draft that was never
    kept.
  - `guide_programs_pass_the_checks` runs the guide's three programs through `create_instrument` as written.
- `cargo test -p inst -p song -p sj --no-fail-fast` passes. `cargo build -p app -p sj` builds.

## What is not done

- **Live playing.** Custom instruments render offline only (`Instrument::render`), as the brief asked.
  Nothing real-time was built, and I did not check whether any live path in the window calls `inst::load`.
- **The Sound picker.** The window does not show custom instruments yet: the brief left `app/` to the
  caller. `inst::list_for(dir)` or `list_instruments` gives what to show.
- **Keeping and discarding in the window.** There is no draft card for instruments (blocks have one). An
  agent can call `accept_instrument` when told to, and the window could call it as `human`.
- **Undo.** Instrument tools are not on the song undo stack. Rejecting a draft is the only way back.
- **Pitch checks** read the fundamental between 0.25 s and 0.75 s into the note. An instrument whose pitch
  glides on purpose (a 303 slide, a pitch drop) has to settle by then. A sound with no pitch at all (a noise
  pad) fails the check.
- **Level.** The guide's synth sits at about -41 dB in a mix, the same as a soft built-in. The checks only
  stop clipping; they do not match the level to the built-ins.
- **Licences.** The warning only looks at the licences Faust lists in the compiled JSON.
- Not heard by anyone.
