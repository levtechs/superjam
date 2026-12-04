# Makeover night: rules for every worker

You are one of four workers building SuperJam's free tracks tonight (repo `/Users/lev/code/superjam`). Read
`docs/song-v2.md` (the contract: model, change format, tools) and `crates/song/src/tracks.rs` (the Rust types,
already written; extend them only if you must, and say so). Why we do this: `docs/research/happy-remix-1.md`.
The goal: an agent's script writes notes, hits, audio clips, curves, buses and ducking into SuperJam instead of baking
WAVs, and the person can then see and change every bit of it in the window.

Rules:
- Work in this checkout. Others edit other files at the same time: touch only the files your brief owns. If you need
  a change in someone else's file, make the smallest one and name it in your report.
- Do not commit, do not switch branches, do not run `cargo clean`, do not make new target dirs or worktrees (the disk
  has about 15 GB free). Build with `cargo build -p <crate>`; `cargo test -p <crate> <filter>` for tests. Another
  worker's half-finished file may break the build for a minute: wait and retry, don't edit their file.
- Keep the whole workspace compiling whenever you stop. Add tests for what you build.
- Write messages and errors the way the codebase does: plain words, short, saying what to do next.
- Never run two renders at once (`sj call render_song`/`export_song_wav`/`measure_tracks`, `sj run`, render examples):
  no `&` loops, no parallel A/B of two binaries. Parallel renders once crashed the Mac (kernel panic). `sj` waits its turn
  and quits past a third of the Mac's memory; if that happens it is a bug, tell the parent.
- Never play sound out loud (no afplay, no transport play).
- Hard stop: 03:45 EST (check `date`). By then everything you have must compile and work, even if smaller than the
  brief. Order your work so the most important part is done first.
- When done (or at 03:45), tell the parent with `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`: what works,
  what doesn't, files touched, how you tested. Also tell it early if you're blocked.
