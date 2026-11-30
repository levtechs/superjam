# Brief: make songs ready to play faster after opening

You work in `/Users/lev/code/superjam` (Rust workspace). Do not commit. Never play sound. Keep disk use small
(about 4 GB is free: no extra target folders, delete what you make in scratch). The Mac is busy: build only the
crates you need (`cargo build -p song` etc.), not the whole workspace again and again.

## Problem
Opening a song shows it at once, but its sound is ready only after the whole song is rendered:
about 2.5 to 4 s for "Demo - Rise" and 9 to 15 s for "Demo - Tres Vozes (horns trade solos)" (the horn synth).
Until then Play shows a spinner. The owner wants this time as short as possible.

How it works now: `app/src/builder.rs` `whole_song()` calls `song::render::stems_cached(song, &perf, RATE,
&mut self.stems)` (`crates/song/src/render.rs`, `StemCache` in memory, per placed section). Drums come from
`kit::Kit::render_straight` (`crates/kit/src/player.rs`, has a shared sample cache), note parts from `crates/inst`
(horns in `crates/inst/src/` horn files: additive synthesis). See `docs/fast-rerender.md` for the last round.

## What to do
1. Measure where the time goes for the four demo songs (copies: run `python3 tools/demo_projects.py <scratch dir>`,
   then open each project folder's song with `song::store::load` in a small example or test). Write the numbers down.
2. Make the first render faster: e.g. render sections in parallel across all cores, speed up the horn and other
   synths (no audible change: compare output before and after, max difference small), avoid repeated work.
3. Make opening a project a second time near instant: persist the stem cache on disk inside the project folder
   (e.g. `<project>/cache/stems/<hash>.bin`, keyed by everything that affects the sound; keep it small, drop old
   entries; ignore it safely when unreadable). The builder creates the cache in `start()` as
   `stems: song::render::StemCache::default()`; you may change only that line and the `whole_song()` call in
   `app/src/builder.rs` (re-read the file right before editing; the main session edits other parts of it).
4. Tests for anything you add (`cargo test -p song -p kit -p inst`), and `cargo build -p app -p sj` must build.

## Hand in
`docs/open-speed.md` with before/after times per demo (first open, second open) and what changed. Report with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` when done. Stop within about 90 minutes.
