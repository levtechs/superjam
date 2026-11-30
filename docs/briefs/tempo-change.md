# Brief: change a song's tempo without losing anything

You work in `/Users/lev/code/superjam` (Rust workspace). Do not commit. Never play sound. About 4 GB of disk is
free: no extra target folders. The Mac is busy (other workers build too): build only the crates you need.
Another worker is speeding up renders in `crates/song/src/render.rs`, `crates/kit`, and the horn synths in
`crates/inst`; do not edit those files (if you must touch `render.rs`, keep it to a few lines and re-read it right
before editing). Do not edit files under `app/` (the main session does the window).

## What the owner wants (his words, shortened)
"Should be able to change bpm. If everything is sequenced, it is a simple change. If there are recorded parts,
they must be stretched to the new tempo. Faster must not change pitch. 5 bpm faster then 5 bpm slower must give
back exactly the same thing: no information loss."

## How songs work
`crates/song/src/model.rs`: a `Song` has `sections` (each with its own `tempo`, `bars`, `meter`, drums, bass,
note parts, and `takes`). A `Take` is a recording (`file`, `at_bar`, `src_start_s`, `len_bars`, `looped`, ...)
played into a section, placed in bars. `crates/song/src/takes.rs` places takes in time. Sequenced parts (drums,
bass, notes) already follow the section's tempo when it changes. Recorded takes do not: they are placed by bar
but play at their recorded speed, so a tempo change puts them out of time.

## What to do
1. Record the tempo a take was played at: a new `Take` field (e.g. `played_bpm: Option<f64>`, serde default,
   filled from the section tempo for old projects and whenever a take is added: `set_take`, the keep path in
   `crates/jam` and `crates/sj/src/jam_tools.rs`).
2. When a section's tempo differs from a take's played tempo, play the take time-stretched by the ratio, pitch
   unchanged, always computed from the untouched original file (never write over it, never stretch a stretched
   file). At the played tempo the original samples play exactly. Use a good stretcher: the WSOLA already in
   `crates/capture` (tighten) or the MIT `signalsmith-stretch` crate; judge by artefact measures and listening
   files. Cache stretched audio (in memory or in the project's cache folder) so changing tempo is quick.
3. A tool to change tempo: `set_tempo {bpm}` scales every section so the first placed section gets `bpm` and the
   others keep their ratio; `set_tempo {section, bpm}` sets one section. Add it to the `sj` tools with a plain
   answer, to the guide, and make it a song change like the others (undoable, `song::store::save`).
4. Tests: round trip (120 to 125 to 120 gives the original song file and bit-identical audio for takes and
   sequenced parts), pitch unchanged after a stretch (measured), lengths right, no clicks at joins.
   `cargo test -p song -p sj -p jam` pass; `cargo build -p app -p sj` builds.

## Hand in
`docs/tempo-change.md` (what changed, measures, listening files in
`~/Library/Application Support/superjam/testdata/tempo-change/` with a README). Report with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` when done. Stop within about 2 hours.
