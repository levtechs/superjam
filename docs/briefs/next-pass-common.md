# Next pass: rules for every worker

Repo `/Users/lev/code/superjam`. The plan is `docs/plans/next-pass.md`. Read the whole plan and then your own part
closely. Four of you work at the same time, plus the lead.

Owners:
- **lead**: plan part 1 (jazz fixes). Its files are `crates/song/src/theory.rs` (chords), `sj run --dry` in
  `crates/sj/src/main.rs`, `python/superjam/__init__.py` curve points, and level curves made relative to the
  track's level. The relative-level work covers the two `"level"` lines in `track_render.rs`, the song format version
  in `crates/song/src/model.rs`/`store.rs`, and the level checks.
- **library** (part 3, agent side): new `crates/song/src/library.rs`, new `crates/sj/src/library_tools.rs`,
  `track_check.rs`, `list_sounds` in `track_tools.rs`, `track_change.rs` (pinning versions), `sj library` in
  `main.rs`, the library sections of guide.md, README and the skill, and the library folder itself.
- **blocks** (part 2, agent side): `create_block`/`set_block` and their checks in `crates/sj/src/tools.rs`, and
  `crates/render/src/check.rs`.
- **instant** (part 4): `app/src/builder.rs` (whole-song path), `app/src/engine.rs`, `crates/song/src/render.rs`,
  `crates/song/src/cache.rs`, the render path in `crates/sj/src/song_tools.rs`, and `crates/song/src/track_render.rs`,
  which this worker owns. Others may make one small, named change there: the library's sound-name resolution, a
  one-track render helper for blocks, and the lead's two level lines.
- **shell** (part 2, window side): `app/src/ui/blocks.rs`, `ui/mixer.rs`, and the File menu in `app/src/ui.rs`.

Rules:
- Touch only your own files. If you need a change in someone else's file, make the smallest one, say so in your
  report, and tell its owner through the parent.
- No commits, no branch switches, no `cargo clean`/`cargo fmt`, no new target dirs or worktrees. Disk is tight (about
  16 GB free). Build with `cargo build -p app -p sj` and test with `cargo test -p <crate> <filter>`. Run tests one
  crate at a time. If another worker's half-finished file breaks the build, wait and retry.
- Keep the workspace compiling whenever you stop. Add tests for what can be tested.
- **Memory: the Mac has 16 GB and parallel renders have crashed it three times.** Never run two renders at once (`sj
  call render_song`/`export_song_wav`/`measure_tracks`, `sj run`, render examples, the drive runner). No `&` loops
  and no A/B of two binaries in parallel. Before a drive run, wait with an anchored pattern:
  `while pgrep -f '^(\./)?target/debug/examples/drive ' >/dev/null; do sleep 5; done`. `sj` already waits for other
  renders and quits past a third of memory. If it quits, that's a bug: report it.
- Test only on copies in `target/tmp/np/<you>/`. Never use the person's projects (`~/projects/*`, the projects in
  `~/Library/Application Support/superjam/projects`). When you run `sj` by hand, set `SJ_CACHE=target/tmp/np/<you>/cache`.
  Delete your copies and caches when you finish.
- Leave `opencode-superjam/` (the opencode plugin) alone: the person is redoing it in another chat. Keep `sj`'s
  CLI and MCP tools backward compatible. Name any tool you add in your report.
- Never play sound out loud.
- Write the way the codebase does: plain words, short messages. In the window, fewer words is better. Every element
  needs a reason to exist, and gestures (drag, Delete, double-click) beat buttons.
- Hard stop 15:00 EST. Do the most important part first.
- Finish with a short report as your last message: what works, what doesn't, files touched, new tools, how you
  tested, and picture paths if any. (`oc.sh --tell` does not reach the parent; your last message does.)
