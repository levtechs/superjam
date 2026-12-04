# Brief: make the free tempo reading right more often

You work alone in `/Users/lev/code/superjam` (Rust workspace). The owner is asleep: no questions, no sound
(never play audio, never open the microphone), no commits, no permission prompts. Stop by **05:40** local time
(check `date`). Report progress once half-way and once at the end with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.

## The problem
When a guitarist plays with no drummer or click going, SuperJam has to read the tempo from the playing
(`crates/analyze`, used by `crates/capture` and `crates/jam`). Read `docs/test-b-results.md` first: the reading is
the weak part. Top choice within 2%: 63% on the simulated set, and only 5 of the owner's 11 real takes. The usual
error is a 3:2 or 2:3 reading (a 116 bpm take read as 74 with 117 offered second) and half tempo on sparse playing.
Three simulated first-time users each named this as the thing that breaks trust.

## The job
Improve the top choice of the free reading (no `known_bpm`) in `crates/analyze`, without changing the public API
(`analyze`, `analyze_full`, `AnalyzeOptions`, `Analysis`, `BeatGrid`, `TempoCandidate`) and without touching the
known-tempo path. The candidates list must still hold the alternatives (the window shows them as buttons).

Ideas, in the order I would try them. Use your judgment.
1. Decide between a candidate and its 2:3, 3:2, 1:2 and 2:1 relatives by how the onsets fall on that grid's own
   subdivisions: a binary feel puts onsets on halves and quarters of the beat, a wrong 3:2 reading puts most onsets
   on thirds. Score each relative on beat, half-beat and third-of-beat positions, and prefer the binary reading
   unless the thirds are really there (shuffle and 6/8 exist: keep a test for them).
2. A mild prior on tempo (most played phrases sit between about 80 and 160 bpm), applied only between relatives.
3. Bar-level evidence: chord changes and accents repeat every bar; the right beat makes 4 beats per bar line up.
4. The crate has an optional `beat-this` feature (see its Cargo.toml and the results doc). If it votes differently
   on the cases the in-house reader gets wrong, combine them, but only if the window build (which uses `analyze`
   without that feature) can still benefit, or say plainly that it needs the feature.

## Pass marks, and honesty
Measure on the three sets the first worker used (find its harness in `crates/analyze` tests, examples or `sim`):
the simulated set, the GuitarSet comping excerpts, and the owner's 11 takes in
`/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav` (project tempos: jam-3 140, jam-5 120, jam-7 92, rocky-groove 116;
others are in the results doc). Read-only on the owner's files.
- Owner's takes: top choice within 2% on at least 8 of 11 (now 5).
- Simulated set: top choice within 2% on at least 80% (now 63%); right tempo in the top 3 at least 95%.
- GuitarSet comping: no worse than now.
Do not tune constants on the owner's 11 takes: tune on the simulated set and GuitarSet, and use the owner's takes
as the check. If a mark is missed, say so with the numbers. A plain "this did not help" is a fine result.

## Rules
- Edit only `crates/analyze/**`. Add an addendum "Tempo reading, second pass" to `docs/test-b-results.md` with a
  before/after table per set and what you changed, in plain words.
- `cargo test -p analyze -p capture -p jam` must pass at the end (some tests need `--release` to meet time limits;
  the first worker's doc says which).
- Disk is tight: use only the workspace `target/`, do not create other build folders, keep scratch files small.
- Other workers build in the same workspace; if a build fails in a crate you did not touch, wait a minute and retry.
