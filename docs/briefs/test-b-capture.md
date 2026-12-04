# Brief: Test B, reading and capturing a recording

You are building two Rust crates of a new music app (working name SuperJam) in `/Users/lev/code/superjam`.
The owner is asleep. Nobody can answer questions or approve anything: decide yourself, write down what you
decided, and keep going. Work until the crates are built, tested and measured.

## Background (read first)

- `docs/plan.md`: sections "4. Capture: the tape", "5. Reading a recording", "6. Fixing timing and reusing
  takes", "13. How I test it without you" and "Test B: capture". They are the specification.
- Who it is for: a guitarist with ideas and no production experience. They play electric guitar (and sing) into
  the app, often loosely and not always to a click. The app must find tempo and key, cut the playing into
  phrases, pick the best repeat, and tighten the timing so it sounds properly played. The same data is later
  handed to an AI agent as text, because the agent cannot hear.

## What you own

Only these paths. Do not edit anything else (other workers are editing other crates right now).

- `crates/analyze/` (placeholder exists, already a workspace member)
- `crates/capture/` (placeholder exists, already a workspace member)
- `docs/test-b-results.md` (you create it)
- Test data under `~/Library/Application Support/superjam/testdata/` (create subfolders as needed)

Rules:

- Do not edit the root `Cargo.toml`. Put any new dependency in your own crate's `Cargo.toml` with an explicit
  version. Workspace dependencies that already exist (`anyhow`, `serde`, `serde_json`, `rustfft`, `hound`) can
  be used with `.workspace = true`.
- The installed toolchain is rustc/cargo 1.95.0. A dependency that needs a newer compiler must be pinned to an
  older version or avoided. Do not install or update toolchains.
- Build and test only your crates: `cargo build -p analyze -p capture`, `cargo test -p analyze -p capture`.
  Other crates may be mid-edit and fail to build; that is not yours to fix.
- No `git commit`, no `git push`. No GUI windows. Never play audio out loud (it is night); analyse files instead.
- Do not send personal or project names to web searches.
- Record every dependency you add (name, version, licence) in the results file.
- Prefer in-house code for core audio analysis (onsets, tempo, key, chords, tighten). Small MIT/Apache crates are
  fine. GPL and non-commercial material is allowed for experiments only and must be flagged in the results.

## Deliverables

### `crates/analyze` (audio in, facts out)

All functions take mono `&[f32]` plus a sample rate and run offline (not on the audio thread).

1. **Onsets:** times and strengths (spectral change peaks). Tuned for plucked guitar and for voice.
2. **Tempo and beats:** tempo estimate with the two or three most likely alternatives (half and double time are
   the classic errors, so return them ranked with scores), beat times, and where bar one is. It must work on a
   free-played phrase of 4 to 16 seconds with no click. Evaluate the `beat-this` crate (MIT, pure Rust, small
   model) against your in-house tracker and keep whichever measures better, or both behind one function.
3. **Key:** pitch-class profile matched to key templates, with a confidence.
4. **Chords:** one chord per beat or half bar (major, minor, power chord, 7th types), smoothed over time.
5. **Single-line notes:** pitch track turned into notes (start, length, MIDI pitch) for hummed or single-string
   lines. The `pyin` crate (MIT) may be used if it builds.
6. A plain-text summary function that states all of the above compactly for an AI agent (for example a chord
   chart per bar, tempo, key, and a tab-like note list).

### `crates/capture`

1. **Tape:** a rolling buffer of the last N minutes of input, each block stamped with the transport position.
   The write path is called from the audio callback: no allocation, no locks, no system calls. Reading and
   analysis happen on another thread.
2. **Phrases:** cut the tape where the playing stops. Each phrase has start, end and loudness.
3. **Rough selection:** given a rough time range, snap it to phrase edges, and to bar lines when a tempo exists.
4. **Best pass:** when a phrase is repeated several times, compare the passes (steadiness, agreement with the
   other passes, clipping, wrong notes) and rank them.
5. **Tighten:** each onset gets a marker pulled toward the nearest grid slot by a strength (default 0.75). Short
   notes are sliced and crossfaded; sustained notes are stretched between markers. Non-destructive: markers are
   data, the as-played audio is kept, and the tightened audio is rendered offline. A time-stretch crate with a
   permissive licence (for example `signalsmith-stretch`, MIT) or in-house WSOLA are both acceptable. Measure
   which sounds cleaner by artefact proxies (see below).
6. **Retake support** in the data model: several passes of one phrase, one marked best, earlier ones kept.
7. **A loop-ready result:** from "Keep" to a clip that loops cleanly on the bar must take under one second of
   processing for an 8-second phrase.

### Test harness (section 13 of the plan)

1. **Simulated guitarist:** a generator that produces guitar-like audio (plucked-string synthesis is enough)
   from a list of notes and chords at a known tempo, with timing errors added in known amounts (random error,
   rushing, dragging, one bad pass among good ones, wrong notes). Ground truth comes with every file.
2. **Real recordings:**
   - The owner's own playing: `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav` (mono, 48 kHz, 16-bit). Read-only.
     The matching project files `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.lupe.db` are SQLite; table `meta` has a
     `project_json` value that includes the project tempo, which is usually what the take was played to. Use
     these as the most important real-world check for tempo detection. Never modify or delete these files.
   - GuitarSet (CC BY 4.0) has real guitar with annotated tempo, chords and notes. Downloading its annotation
     archive and one audio archive from Zenodo is allowed if it helps (about 700 MB; store it under the testdata
     folder). Skip it if the download is slow, and say so.
3. **Scenario test:** one headless run of "play a riff four times with one bad pass, keep the best, tighten it,
   make it loop", fed from a file with an offline clock, with numeric pass marks.

## Pass marks to measure and report

- Tempo within 2% on the simulated set, on GuitarSet if downloaded, and on the owner's recordings; and when it is
  wrong, whether the right tempo is among the ranked alternatives.
- Onset detection precision and recall on the simulated set (50 ms window).
- Key and chord accuracy on the simulated set (and GuitarSet if downloaded).
- Tighten: the spread of onset timing errors must shrink by at least 60% at strength 0.75, with no clicks. Use
  artefact proxies: no broadband spike at slice points beyond what the as-played audio has, no loudness dips
  over 3 dB at joins, pitch unchanged.
- Best pass: the deliberately bad pass is never chosen, and the chosen pass is the cleanest one at least 90% of
  the time on the simulated set.
- Keep to loop-ready in under one second for an 8-second phrase (state the machine: Apple M2).

Report honest numbers, including where it fails. Failing a mark is useful information; hiding it is not.

## Reporting

- Write `docs/test-b-results.md`: what was built, the public API in a few lines per item, the measured numbers
  in tables, known failures, dependencies with licences, and what you would do next.
- While working, send a one-line progress note at each milestone with
  `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`. Do not ask questions that need an answer.
- Your final message: what is done, what is verified with numbers, what is not.
