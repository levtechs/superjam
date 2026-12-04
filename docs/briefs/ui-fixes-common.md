# UI fixes round: rules for every worker

You are one of four workers fixing SuperJam after the person tried the window on a real 22-track remix
(`happy3`). Repo `/Users/lev/code/superjam`. The person's principles, in their words:

- "every feature/ui element should exist for a reason. if it is not necessary then should be removed. not necessary
  if an intuitive/natural key like delete or arrow key or mouse drag replaces it or if option belongs somewhere else"
- "should reduce the number of popup windows. each would be better as a panel"
- Things a DAW user expects should work the way DAWs do (click to place the playhead, drag to move, Delete to
  remove, pinch/scroll to zoom, Space to play).

Rules:
- Work in this checkout. Others edit other files at the same time: touch only the files your brief owns. If you need
  a change in someone else's file, make the smallest one and name it in your report.
- Do not commit, do not switch branches, do not run `cargo clean` or `cargo fmt`, do not make new target dirs or
  worktrees (about 20 GB free). Build with `cargo build -p app -p sj`; tests with `cargo test -p <crate> <filter>`.
  Another worker's half-finished file may break the build for a minute: wait and retry, don't edit their file.
- Keep the whole workspace compiling whenever you stop. Add tests where the code can be tested.
- Try every change in the real window with the drive runner and look at the pictures:
  `cargo run -q -p app --example drive -- SCRIPT --projects target/tmp/ui/<you>/projects --out target/tmp/ui/<you>/out`
  (commands are listed at the top of `app/examples/drive.rs`; coordinates are in points, the picture is 1.5x).
  Your copy of the person's project is in `target/tmp/ui/<you>/projects/Happy Club Remix.sj` (song, shell, seq,
  storage). Never touch `/Users/lev/projects/happy3`: the person has it open. Try narrow and wide windows.
- Write labels and messages the way the codebase does: plain words, short. Fewer words on screen is better.
- Never run two renders at once (`sj call render_song`/`export_song_wav`/`measure_tracks`, `sj run`, render examples):
  no `&` loops, no parallel A/B of two binaries. Parallel renders once crashed the Mac (kernel panic). `sj` waits its turn
  and quits past a third of the Mac's memory; if that happens it is a bug, tell the parent.
- Never play sound out loud (no afplay, no transport play outside the drive runner, which has no sound card).
- Order your work so the most important part is done first. Aim to be done in about 3 hours.
- When done, tell the parent with `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`: what works, what doesn't,
  files touched, how you tested, and the picture paths worth looking at. Also tell it early if you're blocked.
