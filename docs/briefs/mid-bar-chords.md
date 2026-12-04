# Brief: read chords that change in the middle of a bar

You work in `/Users/lev/code/superjam` (Rust workspace). Do not commit. Never play sound. Keep disk use small
(about 4 GB free). The Mac is busy: build only the crates you need, not the whole workspace repeatedly.

## Problem
The owner says chords often change in the middle of a bar (most often half way, on beat 3 in 4/4, but other
places too), and the app read only one chord per bar from his takes. Two readers exist:
- `crates/jam/src/lib.rs` `chords_by_bar` (used when a phrase is kept in the window): already tries two halves of
  a bar, but needs 30% coverage and a confidence of 0.3, so a real half-bar change is often lost.
- `crates/sj/src/jam_tools.rs` `read_recording` (and `keep_phrase`): prints "Chords by bar: C5 | Fmaj7 | ..."
  with one chord per bar.
The per-beat chord estimate is in `crates/analyze` (`ChordSpan { start, end, chord, label, confidence }`).
Songs already accept several chords in a bar: "C G | Am F G | ...", and the Song timeline draws them.

## What to do
1. Build a test set: simulated strummed and arpeggiated progressions (`analyze::sim`: `make_score`, `render`,
   `Timing`) with (a) one chord per bar, (b) a change at half bar, (c) changes on other beats (beat 2 or 4, and
   3/4 time), at several tempos, with timing wobble. Also the owner's takes in
   `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav` (no ground truth: just report what is read and judge it).
2. Make one shared reader (in `crates/jam`, used by both the window and the `sj` tools) that places chords on
   beats and writes a bar as one chord, or two (half bar), or one per beat when that is what was played; no
   chord changes from strum noise. Pass marks: half-bar changes found in at least 80% of bars that have one;
   extra changes in at most 10% of bars that have none; beat-level changes found in at least 60%.
3. `read_recording` and `keep_phrase` print the same chords the window would keep.
4. Tests in `crates/jam/tests/` and `cargo test -p jam -p analyze -p sj` pass; `cargo build -p app -p sj` builds.
   Do not edit files under `app/`.

## Hand in
`docs/mid-bar-chords.md` with the scores before and after and what the owner's takes now read as. Report with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` when done. Stop within about 90 minutes.
