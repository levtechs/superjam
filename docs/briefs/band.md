# Brief: the band (human-feel drums, groove search, bass styles)

You are building one Rust crate of a new music app (working name SuperJam) in `/Users/lev/code/superjam`.
The owner is asleep. Nobody can answer questions or approve anything: decide yourself, write down what you
decided, and keep going. Work until the crate is built, tested and measured.

## Background (read first)

- `docs/plan.md`: sections "3. Drums that sound recorded" (especially "Human feel, made in code" and
  "Grooves"), "4b. The band: styles and suggestions", and the Test B pass marks about drums.
- Who it is for: a guitarist who jams and wants a drummer and a bassist that follow along and sound like people,
  not like a sequencer. The owner's words: "i want the drums to sound as human and real as possible, not ai or
  sequenced. there are many ways to do this by code using a sample pack that may or may not be extensive.
  change volume, offbeatness, etc" and "should be ways to customize this by genre, different bass styles, etc,
  maybe giving them suggestions".

## What exists

- `crates/kit` (finished, do not edit): `kit::groove::load_gmd(path, start_bar, bars) -> Groove { hits, bpm,
  beats }`, `kit::player::Hit { beat: f64, key: u8, vel: u8 }`, `kit::Kit::naked_drums(root)` and
  `Kit::render_loop(&hits, bpm, beats, seed) -> BTreeMap<String, Stem>` (one stereo stem per bus at 44.1 kHz;
  buses kick, snare, hats, toms, overheads, room). See `crates/kit/examples/loop.rs` for a working example that
  renders a groove to WAV files.
- Kit root: `~/Library/Application Support/superjam/kits/naked-drums/Wilkinson Audio/Naked Drums/`.
  Kit keys: kick 36, side stick 37, snare 38 and 40, toms 48/47/45/43/41, ride 51, ride bell 53, crashes 55 and
  57, hi-hat pedal 44, tight 39, closed 42, half open 46, open 49.
- Real drummer performances (Groove MIDI Dataset, CC BY 4.0, 1,150 files, played on an electronic kit by 10
  drummers): `~/Library/Application Support/lupe/patterns/core-grooves/groove/` with `info.csv` (columns:
  drummer, session, id, style, bpm, beat_type, time_signature, midi_filename, audio_filename, duration, split).
  Read-only. `load_gmd` maps the dataset's note numbers to the kit's keys.

## What you own

Only these paths. Do not edit anything else (other workers are editing other crates right now).

- `crates/band/` (placeholder exists, already a workspace member)
- `docs/band-results.md` (you create it)
- Output under `~/Library/Application Support/superjam/testdata/human-drums/` and
  `~/Library/Application Support/superjam/cache/`

Rules:

- Do not edit the root `Cargo.toml`. Add dependencies in `crates/band/Cargo.toml` (`kit.workspace = true`,
  `midly.workspace = true`, `hound.workspace = true`, `anyhow`, `serde`, `serde_json` exist as workspace
  dependencies; anything else with an explicit version).
- The installed toolchain is rustc/cargo 1.95.0. Do not install or update toolchains.
- Build and test only your crate: `cargo build -p band`, `cargo test -p band`. Other crates may be mid-edit.
- No `git commit`, no `git push`. No GUI windows. Never play audio out loud (it is night).
- Do not send personal or project names to web searches.

## Deliverables in `crates/band`

1. **Groove library index:** read every groove once and store, per file and per bar, what is needed to search
   and to learn from: style, tempo, beat or fill, meter, kick/snare/hat patterns on a sixteenth grid, density,
   swing amount, loudness profile. Cache the index on disk so start-up is instant.
2. **Drummer follows you:** given what the app heard in a guitar phrase (tempo, beats per bar, and onset
   positions in beats with strengths), score every groove and return ranked candidates. The first three must
   differ from each other in a useful way (not three near-identical grooves). Input is plain data; do not depend
   on the analysis crate. Also search by words (style names, "busy", "half time", "fill") for the AI agent.
3. **Human feel, learned from the real grooves and applied in code:**
   - Measure from the dataset, per style and per instrument: timing offset from the grid by position in the bar,
     how the offset drifts over time (it is not white noise: neighbouring hits are related, and limbs are
     related to each other), and loudness by position (accents, ghost notes, alternating strong and weak hats,
     build into fills).
   - `flatten(groove)`: rigid grid, constant loudness per instrument. This is what a sequencer produces.
   - `humanize(flat, style, controls, seed)`: puts feel back using the measured model. Controls: Tightness,
     Dynamics, Feel (behind or ahead of the beat). Deterministic for a given seed.
   - It must also work on a pattern that never came from a drummer (for example one written by hand or by an
     AI as a drum tab).
4. **Check:** take real grooves, flatten them, re-humanize them, and compare with the original by numbers
   (offset spread per instrument, drift, cross-limb relation, loudness profile). Also render 6 to 10 trios
   (original, flattened, re-humanized) through the kit to WAV files for a later blind listening test, with a
   key file that says which is which, kept separate from the audio so a listener cannot peek.
5. **Drum tab text:** convert a pattern to compact drum-tab text and back, keeping per-hit human offsets and
   loudness where possible (the agent reads and writes patterns this way).
6. **One-step edits** that keep the human offsets: half time, double time, hats to ride, simpler, busier,
   swing, add a fill, play softer.
7. **Bass styles as data, not code:** a style is a rhythm template plus note-choice rules. Given chords per bar
   and a tempo, produce note events. Start with: steady eighths on the root, root and fifth, walking (chord
   notes with approach notes), bossa. Options: busier or simpler, follow the kick, octave jumps. A function
   that suggests the three best-fitting styles for a tempo and feel.

## Pass marks to measure and report

- Re-humanized grooves match the original's statistics clearly better than the flattened ones, on a held-out
  set of grooves the model was not fitted on. State which statistics and by how much.
- The first three follow-me candidates differ (define and report a distance) and come from a sensible style and
  tempo range for at least 10 synthetic test phrases.
- Tab round trip keeps every hit, with timing within 1 ms and loudness within 1 step when offsets are kept.
- Index build time, cache size, and search time (target: search under 50 ms).

Report honest numbers, including where it fails.

## Reporting

- Write `docs/band-results.md`: what was built, the public API in a few lines per item, measured numbers in
  tables, known gaps (for example which styles the dataset lacks), and what you would do next.
- While working, send a one-line progress note at each milestone with
  `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`. Do not ask questions that need an answer.
- Your final message: what is done, what is verified with numbers, what is not.
